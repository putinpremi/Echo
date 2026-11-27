use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::Arc;
use rustfft::{num_complex::Complex, Fft, FftPlanner};

pub const FFT_SIZE: usize = 1024;
pub const SPECTRUM_BANDS: usize = 32;

#[derive(Debug, Clone, Default)]
pub struct FftMetrics {
    pub sub_bass: f32,
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub energy: f32,
    pub beat: f32,
    pub spectrum: Vec<f32>,
}

pub struct FftAnalyzer {
    fft: Arc<dyn Fft<f32>>,
    hann_window: Vec<f32>,
    mono_ring: VecDeque<f32>,
    scratch: Vec<Complex<f32>>,
    spectrum: Vec<f32>,
    sub_bass: f32,
    bass: f32,
    mid: f32,
    high: f32,
    energy: f32,
    beat: f32,
    rolling_bass: f32,
}

impl FftAnalyzer {
    pub fn new() -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let hann_window = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos()))
            .collect();

        Self {
            fft,
            hann_window,
            mono_ring: VecDeque::from(vec![0.0; FFT_SIZE]),
            scratch: vec![Complex::new(0.0, 0.0); FFT_SIZE],
            spectrum: vec![0.0; SPECTRUM_BANDS],
            sub_bass: 0.0,
            bass: 0.0,
            mid: 0.0,
            high: 0.0,
            energy: 0.0,
            beat: 0.0,
            rolling_bass: 0.0,
        }
    }

    pub fn push_stereo_interleaved(&mut self, samples: &[f32]) {
        for pair in samples.chunks_exact(2) {
            let mono = (pair[0] + pair[1]) * 0.5;
            if self.mono_ring.len() >= FFT_SIZE {
                self.mono_ring.pop_front();
            }
            self.mono_ring.push_back(mono);
        }
    }

    pub fn decay(&mut self) {
        let factor = 0.82;
        self.sub_bass *= factor;
        self.bass *= factor;
        self.mid *= factor;
        self.high *= factor;
        self.energy *= factor;
        self.beat *= 0.78;
        for val in &mut self.spectrum {
            *val *= factor;
        }
    }

    pub fn compute(&mut self, sample_rate: u32) -> FftMetrics {
        if self.mono_ring.len() < FFT_SIZE || sample_rate == 0 {
            return self.snapshot();
        }

        for (i, sample) in self.mono_ring.iter().enumerate() {
            self.scratch[i] = Complex::new(sample * self.hann_window[i], 0.0);
        }
        self.fft.process(&mut self.scratch);

        let nyquist_bins = FFT_SIZE / 2;
        let hz_per_bin = sample_rate as f32 / FFT_SIZE as f32;
        let norm = 2.0 / FFT_SIZE as f32;

        let band_energy = |low_hz: f32, high_hz: f32| -> f32 {
            let start = ((low_hz / hz_per_bin).floor() as usize).clamp(1, nyquist_bins - 1);
            let end = ((high_hz / hz_per_bin).ceil() as usize).clamp(start + 1, nyquist_bins);
            let mut sum = 0.0_f32;
            for bin in start..end {
                let mag = self.scratch[bin].norm() * norm;
                sum += mag;
            }
            let avg = sum / (end - start) as f32;
            (avg * 14.0).sqrt().clamp(0.0, 1.0)
        };

        let raw_sub = band_energy(20.0, 80.0);
        let raw_bass = band_energy(60.0, 220.0);
        let raw_mid = band_energy(250.0, 2400.0);
        let raw_high = band_energy(2500.0, 14000.0);
        let raw_energy = (raw_sub * 0.25 + raw_bass * 0.35 + raw_mid * 0.25 + raw_high * 0.15).clamp(0.0, 1.0);

        let smooth = |prev: f32, target: f32| -> f32 {
            let alpha = if target > prev { 0.45 } else { 0.18 };
            prev + (target - prev) * alpha
        };

        self.sub_bass = smooth(self.sub_bass, raw_sub);
        self.bass = smooth(self.bass, raw_bass);
        self.mid = smooth(self.mid, raw_mid);
        self.high = smooth(self.high, raw_high);
        self.energy = smooth(self.energy, raw_energy);

        // Transient beat pulse detection on bass energy
        self.rolling_bass = self.rolling_bass * 0.92 + raw_bass * 0.08;
        if raw_bass > (self.rolling_bass * 1.28).max(0.22) {
            self.beat = 1.0;
        } else {
            self.beat *= 0.84;
        }

        // 32 logarithmic bands from 30Hz to 16kHz
        let min_hz = 30.0_f32;
        let max_hz = 16000.0_f32.min(sample_rate as f32 * 0.48);
        let ratio = (max_hz / min_hz).powf(1.0 / SPECTRUM_BANDS as f32);

        for band in 0..SPECTRUM_BANDS {
            let f_lo = min_hz * ratio.powi(band as i32);
            let f_hi = min_hz * ratio.powi((band + 1) as i32);
            let val = band_energy(f_lo, f_hi);
            self.spectrum[band] = smooth(self.spectrum[band], val);
        }

        self.snapshot()
    }

    pub fn snapshot(&self) -> FftMetrics {
        FftMetrics {
            sub_bass: self.sub_bass,
            bass: self.bass,
            mid: self.mid,
            high: self.high,
            energy: self.energy,
            beat: self.beat,
            spectrum: self.spectrum.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_detects_low_frequency_sine() {
        let mut analyzer = FftAnalyzer::new();
        let sample_rate = 48_000_u32;
        let mut samples = Vec::with_capacity(FFT_SIZE * 2);
        for i in 0..FFT_SIZE {
            let t = i as f32 / sample_rate as f32;
            let val = (2.0 * PI * 75.0 * t).sin() * 0.7;
            samples.push(val);
            samples.push(val);
        }
        analyzer.push_stereo_interleaved(&samples);
        let metrics = analyzer.compute(sample_rate);
        assert!(metrics.bass > 0.3, "Expected strong bass, got {}", metrics.bass);
        assert!(
            metrics.bass > metrics.high * 3.0,
            "Expected bass ({}) >> high ({})",
            metrics.bass,
            metrics.high
        );
        assert_eq!(metrics.spectrum.len(), SPECTRUM_BANDS);
    }

    #[test]
    fn fft_silence_is_near_zero() {
        let mut analyzer = FftAnalyzer::new();
        let samples = vec![0.0_f32; FFT_SIZE * 2];
        analyzer.push_stereo_interleaved(&samples);
        let metrics = analyzer.compute(48_000);
        assert!(metrics.energy < 0.01);
    }
}
