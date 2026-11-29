<script lang="ts">
  import type { AudioDeviceInfo, ResolverStatus } from "../types";

  interface Props {
    themeMode: "dark" | "light";
    lowEndMode: boolean;
    audioDevices: AudioDeviceInfo[];
    preferredDevice: string | null;
    resolverStatus: ResolverStatus | null;
    onSetTheme: (mode: "dark" | "light") => void;
    onSetLowEnd: (enabled: boolean) => void;
    onSelectAudioDevice: (name: string) => void;
    onRefreshDevices: () => void;
    onClearCache: () => void;
    formatBytes: (bytes: number) => string;
  }

  let {
    themeMode,
    lowEndMode,
    audioDevices,
    preferredDevice,
    resolverStatus,
    onSetTheme,
    onSetLowEnd,
    onSelectAudioDevice,
    onRefreshDevices,
    onClearCache,
    formatBytes,
  }: Props = $props();

  let targetMode = $state("Flat Reference (Apple Pure)");
  let bassGain = $state(0.0);
  let tiltGain = $state(0.0);
</script>

<section class="settings-root">
  <header class="settings-head">
    <div>
      <span class="kicker">AUDIO ENGINE & APPEARANCE</span>
      <h1>Settings & AutoEQ</h1>
    </div>

    <!-- Segmented Liquid Glass Dark / Light Switch -->
    <div class="segmented-glass" role="group" aria-label="Appearance mode">
      <button
        type="button"
        class:active={themeMode === "dark"}
        onclick={() => onSetTheme("dark")}
      >
        Dark Glass
      </button>
      <button
        type="button"
        class:active={themeMode === "light"}
        onclick={() => onSetTheme("light")}
      >
        Light Glass
      </button>
    </div>
  </header>

  <div class="settings-grid">
    <!-- Low-End Smooth Mode -->
    <div class="glass-card">
      <div class="card-row">
        <div>
          <h3>Low-End Smooth Mode</h3>
          <p>
            Turns off heavy glass blur and throttles visualizer frame rate to ~30 Hz for weaker GPUs without affecting audio quality.
          </p>
        </div>
        <button
          type="button"
          class="ios-switch"
          class:on={lowEndMode}
          aria-label="Toggle Low-End Smooth Mode"
          aria-pressed={lowEndMode}
          onclick={() => onSetLowEnd(!lowEndMode)}
        >
          <span class="knob"></span>
        </button>
      </div>
    </div>

    <!-- Audio Output Device -->
    <div class="glass-card">
      <div class="card-top">
        <div>
          <h3>Audio Output Device</h3>
          <p>Select your speakers, DAC, or headphones</p>
        </div>
        <button type="button" class="glass-btn" onclick={onRefreshDevices}>Refresh</button>
      </div>

      <div class="device-list">
        {#if audioDevices.length === 0}
          <span class="empty-note">Default system audio device active</span>
        {:else}
          {#each audioDevices as dev (dev.name)}
            {@const isSelected = preferredDevice ? preferredDevice === dev.name : dev.isDefault}
            <button
              type="button"
              class="device-row"
              class:active={isSelected}
              onclick={() => onSelectAudioDevice(dev.name)}
            >
              <span>{dev.name}</span>
              {#if isSelected}
                <span class="active-tag">Active</span>
              {/if}
            </button>
          {/each}
        {/if}
      </div>
    </div>

    <!-- Frequency Response Preview Card (Monochrome Liquid Glass) -->
    <div class="glass-card span-wide">
      <div class="card-top">
        <div>
          <h3>Frequency Response Target</h3>
          <p>Preview EQ response curve shaping (visual reference)</p>
        </div>
        <select class="glass-select" bind:value={targetMode}>
          <option>Flat Reference (Apple Pure)</option>
          <option>Harman Neutral</option>
          <option>Warm Acoustic</option>
        </select>
      </div>

      <div class="curve-box">
        <svg viewBox="0 0 600 150" preserveAspectRatio="none" class="curve-svg">
          <line x1="0" y1="38" x2="600" y2="38" stroke="currentColor" stroke-opacity="0.1" />
          <line x1="0" y1="75" x2="600" y2="75" stroke="currentColor" stroke-opacity="0.14" stroke-dasharray="4 4" />
          <line x1="0" y1="112" x2="600" y2="112" stroke="currentColor" stroke-opacity="0.1" />
          <path
            d={`M 0 ${75 - bassGain * 4} C 150 ${75 - bassGain * 2}, 300 ${75 + tiltGain * 2}, 600 ${75 - tiltGain * 4}`}
            fill="none"
            stroke="currentColor"
            stroke-width="2.4"
            stroke-opacity="0.9"
          />
          <path
            d="M 0 75 C 140 62, 260 92, 420 68 C 500 58, 560 80, 600 76"
            fill="none"
            stroke="currentColor"
            stroke-width="1.4"
            stroke-opacity="0.35"
          />
        </svg>
      </div>

      <div class="sliders-row">
        <label class="slider-control">
          <div class="slider-head">
            <span>Bass Shelf</span>
            <strong>{bassGain >= 0 ? "+" : ""}{bassGain.toFixed(1)} dB</strong>
          </div>
          <input type="range" min="-6" max="6" step="0.5" bind:value={bassGain} />
        </label>

        <label class="slider-control">
          <div class="slider-head">
            <span>Spectral Tilt</span>
            <strong>{tiltGain >= 0 ? "+" : ""}{tiltGain.toFixed(1)} dB/oct</strong>
          </div>
          <input type="range" min="-4" max="4" step="0.5" bind:value={tiltGain} />
        </label>
      </div>
    </div>

    <!-- Stream Cache & Resolver Info -->
    <div class="glass-card">
      <div class="card-top">
        <div>
          <h3>Stream Cache</h3>
          <p>
            {#if resolverStatus}
              {resolverStatus.cacheFiles} files · {formatBytes(resolverStatus.cacheBytes)} used
            {:else}
              Calculating cache usage...
            {/if}
          </p>
        </div>
        <button type="button" class="glass-btn" onclick={onClearCache}>Clear Cache</button>
      </div>
    </div>
  </div>
</section>

<style>
  .settings-root {
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 4px 2px 24px;
  }

  .settings-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 14px;
  }

  .kicker {
    display: block;
    font-size: 0.68rem;
    font-weight: 700;
    letter-spacing: 0.1em;
    color: var(--text-muted);
    margin-bottom: 4px;
  }

  .settings-head h1 {
    margin: 0;
    font-size: 1.75rem;
    font-weight: 700;
    letter-spacing: -0.025em;
    color: var(--text-primary);
  }

  .segmented-glass {
    display: inline-flex;
    padding: 4px;
    border-radius: 999px;
    background: var(--bg-glass-pill);
    backdrop-filter: var(--glass-blur-soft);
    -webkit-backdrop-filter: var(--glass-blur-soft);
    border: 1px solid var(--glass-border);
  }

  .segmented-glass button {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    border-radius: 999px;
    padding: 7px 16px;
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease;
  }

  .segmented-glass button.active {
    background: var(--accent);
    color: var(--accent-contrast);
    font-weight: 600;
  }

  .settings-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 14px;
  }

  .glass-card {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 20px;
    border-radius: 24px;
    background: var(--bg-glass);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow-soft);
  }

  .span-wide {
    grid-column: 1 / -1;
  }

  .card-row,
  .card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .glass-card h3 {
    margin: 0;
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .glass-card p {
    margin: 4px 0 0;
    font-size: 0.8rem;
    line-height: 1.4;
    color: var(--text-secondary);
  }

  /* Pure Liquid Glass Switch (zero green) */
  .ios-switch {
    position: relative;
    width: 48px;
    height: 28px;
    border-radius: 999px;
    border: 1px solid var(--glass-border-strong);
    background: var(--accent-soft);
    padding: 3px;
    cursor: pointer;
    flex-shrink: 0;
    transition: background 0.16s ease;
  }

  .ios-switch .knob {
    display: block;
    width: 20px;
    height: 20px;
    border-radius: 999px;
    background: var(--text-primary);
    transition: transform 0.18s cubic-bezier(0.22, 1, 0.36, 1), background 0.16s ease;
  }

  .ios-switch.on {
    background: var(--accent);
    border-color: transparent;
  }

  .ios-switch.on .knob {
    transform: translateX(20px);
    background: var(--accent-contrast);
  }

  .glass-btn {
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    border-radius: 999px;
    padding: 7px 14px;
    font-size: 0.78rem;
    font-weight: 500;
    cursor: pointer;
    flex-shrink: 0;
  }

  .glass-btn:hover {
    background: var(--bg-card-hover);
  }

  .glass-select {
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    border-radius: 999px;
    padding: 7px 14px;
    font-size: 0.78rem;
    outline: none;
  }

  .device-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .empty-note {
    font-size: 0.8rem;
    color: var(--text-muted);
  }

  .device-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    border-radius: 14px;
    border: 1px solid var(--glass-border);
    background: var(--bg-card);
    color: var(--text-primary);
    font-size: 0.82rem;
    cursor: pointer;
    text-align: left;
  }

  .device-row.active {
    background: var(--bg-glass-strong);
    border-color: var(--glass-border-strong);
    font-weight: 600;
  }

  .active-tag {
    font-size: 0.7rem;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--accent-contrast);
  }

  .curve-box {
    width: 100%;
    height: 140px;
    border-radius: 18px;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
    padding: 10px 14px;
    color: var(--text-primary);
  }

  .curve-svg {
    width: 100%;
    height: 100%;
    display: block;
  }

  .sliders-row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 18px;
  }

  .slider-control {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .slider-head {
    display: flex;
    justify-content: space-between;
    font-size: 0.8rem;
    color: var(--text-secondary);
  }

  .slider-head strong {
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }

  .slider-control input[type="range"] {
    width: 100%;
  }
</style>
