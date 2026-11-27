<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
  import echoLogo from "./assets/echo-logo.jpg";
  import VerciStage, { type VerciTheme } from "./lib/components/VerciStage.svelte";
  import {
    clearAudioCache,
    fetchLyrics,
    getAudioDevices,
    getCurrentLyrics,
    getCurrentPalette,
    getGlowConfig,
    getLyricsConfig,
    getMonitors,
    getPlaybackState,
    getResolverStatus,
    pickAudioFiles,
    pickAudioFolder,
    playDemo,
    playTrack,
    prefetchTrack,
    scanFiles,
    searchSongs,
    seekTo,
    setAudioDevice,
    setGlowConfig,
    setLyricsConfig,
    setPlaying,
    setVolume,
    stopPlayback,
    subscribeAudioFrames,
    togglePlayPause,
  } from "./lib/playerApi";
  import { findActiveLineIndex, wordSweepProgress } from "./lib/lyricsSync";
  import type {
    AudioDeviceInfo,
    AudioFrame,
    ColorPalette,
    GlowConfig,
    LyricsConfig,
    LyricsTrack,
    MonitorInfo,
    ResolverStatus,
    TrackInfo,
  } from "./lib/types";

  let queue = $state<TrackInfo[]>([]);
  let searchQuery = $state("");
  let searchResults = $state<TrackInfo[]>([]);
  let isSearching = $state(false);
  let activeTab = $state<"stage" | "discover" | "lyrics">("discover");

  let currentIndex = $state<number>(-1);
  let currentTrack = $state<TrackInfo | null>(null);
  let isPlaying = $state(false);
  let isStopped = $state(false);
  let isBuffering = $state(false);
  let bufferingLabel = $state("");
  let positionMs = $state(0);
  let durationMs = $state(0);
  let volume = $state(0.8);
  let sampleRate = $state(48000);
  let errorMsg = $state<string | null>(null);
  let isDraggingOver = $state(false);

  let resolverStatus = $state<ResolverStatus | null>(null);
  let showResolverMenu = $state(false);
  let showGlowMenu = $state(false);
  let showLyricsMenu = $state(false);
  let showAudioMenu = $state(false);
  let audioDevices = $state<AudioDeviceInfo[]>([]);
  let preferredDevice = $state<string | null>(null);
  let glowConfig = $state<GlowConfig>({
    enabled: false,
    intensity: 0.85,
    thickness: 0.38,
    blur: 0.42,
    colorMode: "album",
    customColor1: "#ff3b30",
    customColor2: "#ff9500",
    reactMode: "pulse",
    monitorIndex: 0,
  });
  let lyricsConfig = $state<LyricsConfig>({
    enabled: false,
    fontScale: 1.0,
    opacity: 0.86,
    clickThrough: false,
    offsetMs: 0,
  });
  let lyrics = $state<LyricsTrack | null>(null);
  let isLoadingLyrics = $state(false);
  let smoothPosMs = $state(0);
  let lastFramePosMs = 0;
  let lastFramePerf = 0;
  let lyricsScrollEl = $state<HTMLDivElement | null>(null);
  let lastScrolledLine = -1;
  let lyricsRafId = 0;
  let verciOpen = $state(false);
  let verciTheme = $state<VerciTheme>("constellation");
  let verciFullscreen = $state(false);
  let verciClock = $state(true);
  let verciOled = $state(false);
  let monitors = $state<MonitorInfo[]>([]);
  let palette = $state<ColorPalette>({
    primary: [0.91, 0.36, 1.0],
    secondary: [0.36, 0.88, 1.0],
    accent: [0.49, 0.36, 1.0],
    glow: [0.68, 0.32, 0.98],
    hexes: ["#e85cff", "#5ce1ff", "#7c5cff", "#ae52fa"],
  });

  // Live FFT metrics from Rust audio engine
  let subBass = $state(0);
  let bass = $state(0);
  let mid = $state(0);
  let high = $state(0);
  let beat = $state(0);
  let spectrum = $state<number[]>(new Array(32).fill(0));

  let isSeeking = false;
  let lastEndedCount = 0;
  let playSeq = 0;
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let rafId = 0;

  function formatMs(ms: number): string {
    const totalSec = Math.max(0, Math.floor(ms / 1000));
    const min = Math.floor(totalSec / 60);
    const sec = totalSec % 60;
    return `${min}:${sec.toString().padStart(2, "0")}`;
  }

  function formatBytes(bytes: number): string {
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  function coverFor(track: TrackInfo | null): string | null {
    if (!track) return null;
    return track.coverDataUrl ?? track.coverUrl ?? null;
  }

  function appendTracks(tracks: TrackInfo[]): number {
    if (tracks.length === 0) return -1;
    const existingIds = new Set(queue.map((t) => t.id));
    const uniqueNew = tracks.filter((t) => !existingIds.has(t.id));
    const firstAddedIndex = queue.length;
    if (uniqueNew.length > 0) {
      queue = [...queue, ...uniqueNew];
    }
    return uniqueNew.length > 0 ? firstAddedIndex : queue.findIndex((t) => t.id === tracks[0].id);
  }

  async function refreshResolverStatus() {
    try {
      resolverStatus = await getResolverStatus();
    } catch {
      // Ignore non-fatal status check
    }
  }

  async function playQueueIndex(idx: number) {
    if (idx < 0 || idx >= queue.length) return;
    const seq = ++playSeq;
    errorMsg = null;
    const track = queue[idx];
    currentIndex = idx;
    currentTrack = track;
    isPlaying = false;
    isStopped = false;
    positionMs = 0;
    durationMs = track.durationMs;
    isBuffering = track.source !== "local" && !track.isDemo && !track.cached;
    bufferingLabel = isBuffering ? `Pulling ad-free audio for ${track.title}...` : "";
    try {
      const snap = await playTrack(track);
      if (seq !== playSeq) return;
      applySnapshot(snap);
      refreshResolverStatus();

      // Background pre-fetch next track in queue for instant gapless switch
      if (queue.length > 1) {
        const nextIdx = (idx + 1) % queue.length;
        const nextTrack = queue[nextIdx];
        if (nextTrack && nextTrack.source !== "local" && !nextTrack.isDemo && !nextTrack.cached) {
          prefetchTrack(nextTrack).catch(() => {});
        }
      }
    } catch (e) {
      if (seq === playSeq) {
        errorMsg = String(e);
      }
    } finally {
      if (seq === playSeq) {
        isBuffering = false;
        bufferingLabel = "";
      }
    }
  }

  async function handlePlaySearchResult(track: TrackInfo) {
    const idx = appendTracks([track]);
    if (idx >= 0) {
      await playQueueIndex(idx);
    }
  }

  function handleQueueSearchResult(track: TrackInfo) {
    appendTracks([track]);
  }

  async function handleSearchSubmit(e?: Event) {
    e?.preventDefault();
    const q = searchQuery.trim();
    if (!q) return;
    errorMsg = null;
    isSearching = true;
    activeTab = "discover";
    try {
      searchResults = await searchSongs(q);
    } catch (err) {
      errorMsg = String(err);
    } finally {
      isSearching = false;
    }
  }

  function applySnapshot(snap: Awaited<ReturnType<typeof getPlaybackState>>) {
    isPlaying = snap.isPlaying;
    if (!isSeeking) {
      positionMs = snap.positionMs;
    }
    durationMs = snap.durationMs;
    volume = snap.volume;
    sampleRate = snap.sampleRate;
    if (snap.currentTrack) {
      currentTrack = snap.currentTrack;
      const matchedIdx = queue.findIndex((t) => t.id === snap.currentTrack?.id);
      if (matchedIdx >= 0) {
        currentIndex = matchedIdx;
      }
    }
  }

  async function handleAddFiles() {
    errorMsg = null;
    try {
      const tracks = await pickAudioFiles();
      const idx = appendTracks(tracks);
      if (idx >= 0 && currentTrack === null) {
        await playQueueIndex(idx);
      }
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleAddFolder() {
    errorMsg = null;
    try {
      const tracks = await pickAudioFolder();
      const idx = appendTracks(tracks);
      if (idx >= 0 && currentTrack === null) {
        await playQueueIndex(idx);
      }
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handlePlayDemo() {
    errorMsg = null;
    isStopped = false;
    try {
      const snap = await playDemo();
      applySnapshot(snap);
      if (snap.currentTrack) {
        const idx = appendTracks([snap.currentTrack]);
        currentIndex = idx;
      }
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleTogglePlay() {
    if (isBuffering) return;
    if (!currentTrack || isStopped) {
      if (queue.length > 0) {
        const idx = currentIndex >= 0 && currentIndex < queue.length ? currentIndex : 0;
        await playQueueIndex(idx);
      } else {
        await handlePlayDemo();
      }
      return;
    }
    const snap = await togglePlayPause();
    // Only reload if backend genuinely has no loaded audio source (e.g. ended/stopped)
    if (!snap.hasSource) {
      if (queue.length > 0) {
        const idx = currentIndex >= 0 && currentIndex < queue.length ? currentIndex : 0;
        await playQueueIndex(idx);
      } else {
        await handlePlayDemo();
      }
      return;
    }
    applySnapshot(snap);
  }

  async function handlePrev() {
    if (queue.length === 0) return;
    if (positionMs > 3000) {
      const snap = await seekTo(0);
      applySnapshot(snap);
      return;
    }
    const prevIdx = currentIndex > 0 ? currentIndex - 1 : queue.length - 1;
    await playQueueIndex(prevIdx);
  }

  async function handleNext() {
    if (queue.length === 0) return;
    const nextIdx = (currentIndex + 1) % queue.length;
    await playQueueIndex(nextIdx);
  }

  async function handleStop() {
    isStopped = true;
    const snap = await stopPlayback();
    applySnapshot(snap);
    positionMs = 0;
  }

  async function handleVolumeInput(e: Event) {
    const val = Number((e.target as HTMLInputElement).value);
    volume = val;
    await setVolume(val);
  }

  function handleSeekInput(e: Event) {
    isSeeking = true;
    positionMs = Number((e.target as HTMLInputElement).value);
  }

  async function handleSeekCommit(e: Event) {
    const target = Number((e.target as HTMLInputElement).value);
    isSeeking = false;
    const snap = await seekTo(target);
    applySnapshot(snap);
  }

  async function refreshAudioDevices() {
    try {
      audioDevices = await getAudioDevices();
    } catch {
      // Ignore non-fatal
    }
  }

  async function selectAudioDevice(name: string | null) {
    preferredDevice = name;
    try {
      audioDevices = await setAudioDevice(name);
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function updateGlow(patch: Partial<GlowConfig>) {
    const next: GlowConfig = { ...glowConfig, ...patch };
    glowConfig = next;
    try {
      glowConfig = await setGlowConfig(next);
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function updateLyricsConfig(patch: Partial<LyricsConfig>) {
    const next: LyricsConfig = { ...lyricsConfig, ...patch };
    lyricsConfig = next;
    try {
      lyricsConfig = await setLyricsConfig(next);
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleRefreshLyrics() {
    if (!currentTrack || isLoadingLyrics) return;
    isLoadingLyrics = true;
    try {
      lyrics = await fetchLyrics(currentTrack);
      lastScrolledLine = -1;
    } catch (e) {
      errorMsg = String(e);
    } finally {
      isLoadingLyrics = false;
    }
  }

  async function jumpToLyricLine(startMs: number) {
    if (!currentTrack || lyrics?.syncMode === "plain") return;
    const target = Math.max(0, startMs + lyricsConfig.offsetMs);
    lastFramePosMs = target;
    lastFramePerf = performance.now();
    smoothPosMs = target;
    const snap = await seekTo(target);
    applySnapshot(snap);
  }

  function openVerciStage(theme?: VerciTheme) {
    if (theme) verciTheme = theme;
    verciOpen = true;
    showGlowMenu = false;
    showLyricsMenu = false;
    showResolverMenu = false;
    showAudioMenu = false;
  }

  async function toggleVerciFullscreen() {
    const next = !verciFullscreen;
    verciFullscreen = next;
    try {
      await getCurrentWebviewWindow().setFullscreen(next);
    } catch {
      verciFullscreen = false;
    }
  }

  async function exitVerciStage() {
    verciOpen = false;
    if (verciFullscreen) {
      verciFullscreen = false;
      try {
        await getCurrentWebviewWindow().setFullscreen(false);
      } catch {
        // ignore non-fatal
      }
    }
  }

  const activeLyricIndex = $derived.by(() => {
    if (!lyrics || lyrics.syncMode === "plain" || lyrics.syncMode === "none") return -1;
    // +80ms compensates for shared WASAPI audio buffer latency so highlights match what you hear;
    // negative offsetMs shifts lyrics earlier (advances effPos).
    return findActiveLineIndex(lyrics.lines, Math.max(0, smoothPosMs + 80 - lyricsConfig.offsetMs));
  });

  async function handleClearCache() {
    try {
      resolverStatus = await clearAudioCache();
      queue = queue.map((t) => (t.source === "local" || t.isDemo ? t : { ...t, cached: false }));
      searchResults = searchResults.map((t) => ({ ...t, cached: false }));
    } catch (e) {
      errorMsg = String(e);
    }
  }

  function drawSpectrum() {
    if (!canvasEl) return;
    const ctx = canvasEl.getContext("2d");
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const rect = canvasEl.getBoundingClientRect();
    const w = Math.max(1, Math.floor(rect.width * dpr));
    const h = Math.max(1, Math.floor(rect.height * dpr));
    if (canvasEl.width !== w || canvasEl.height !== h) {
      canvasEl.width = w;
      canvasEl.height = h;
    }

    ctx.clearRect(0, 0, w, h);

    const bars = spectrum.length;
    const gap = 5 * dpr;
    const barWidth = Math.max(2, (w - gap * (bars - 1)) / bars);

    for (let i = 0; i < bars; i++) {
      const mag = Math.max(0.03, spectrum[i] ?? 0);
      const barH = Math.max(4 * dpr, mag * (h - 10 * dpr));
      const x = i * (barWidth + gap);
      const y = h - barH;

      const grad = ctx.createLinearGradient(0, y, 0, h);
      grad.addColorStop(0, beat > 0.45 ? "#5ce1ff" : "#e85cff");
      grad.addColorStop(1, "rgba(86, 128, 255, 0.24)");

      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.roundRect(x, y, barWidth, barH, 4 * dpr);
      ctx.fill();
    }

    if (isPlaying) {
      rafId = requestAnimationFrame(drawSpectrum);
    } else {
      rafId = 0;
    }
  }

  $effect(() => {
    if (activeTab === "stage") {
      if (isPlaying && !rafId) {
        rafId = requestAnimationFrame(drawSpectrum);
      } else if (!isPlaying) {
        drawSpectrum();
      }
    } else if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
  });

  function tickLyricsClock() {
    if (isPlaying && !isSeeking) {
      smoothPosMs = lastFramePosMs + Math.min(250, Math.max(0, performance.now() - lastFramePerf));
      lyricsRafId = requestAnimationFrame(tickLyricsClock);
    } else {
      smoothPosMs = positionMs;
      lyricsRafId = 0;
    }
  }

  $effect(() => {
    if ((activeTab === "lyrics" || activeTab === "stage" || verciOpen) && isPlaying) {
      if (!lyricsRafId) {
        lyricsRafId = requestAnimationFrame(tickLyricsClock);
      }
    } else {
      if (lyricsRafId) {
        cancelAnimationFrame(lyricsRafId);
        lyricsRafId = 0;
      }
      smoothPosMs = positionMs;
    }
  });

  $effect(() => {
    if (activeTab !== "lyrics" || !lyricsScrollEl) return;
    if (activeLyricIndex < 0 || activeLyricIndex === lastScrolledLine) return;
    lastScrolledLine = activeLyricIndex;
    const el = lyricsScrollEl.querySelector<HTMLElement>(`[data-line-idx="${activeLyricIndex}"]`);
    if (el) {
      el.scrollIntoView({ behavior: "smooth", block: "center" });
    }
  });

  onMount(() => {
    let disposed = false;

    subscribeAudioFrames((frame: AudioFrame) => {
      if (disposed || isBuffering) return;
      if (frame.trackId && currentTrack && frame.trackId !== currentTrack.id) {
        return;
      }
      isPlaying = frame.isPlaying;
      if (!isSeeking) {
        positionMs = frame.positionMs;
        lastFramePosMs = frame.positionMs;
        lastFramePerf = performance.now();
        if (!lyricsRafId) smoothPosMs = frame.positionMs;
      }
      if (frame.durationMs > 0) {
        durationMs = frame.durationMs;
      }
      subBass = frame.subBass;
      bass = frame.bass;
      mid = frame.mid;
      high = frame.high;
      beat = frame.beat;
      spectrum = frame.spectrum;
    });

    getPlaybackState().then((snap) => {
      if (!disposed) {
        lastEndedCount = snap.endedCount;
        applySnapshot(snap);
      }
    });
    refreshResolverStatus();
    refreshAudioDevices();
    getGlowConfig().then((cfg) => {
      if (!disposed) glowConfig = cfg;
    }).catch(() => {});
    getLyricsConfig().then((cfg) => {
      if (!disposed) lyricsConfig = cfg;
    }).catch(() => {});
    getCurrentLyrics().then((lyr) => {
      if (!disposed && lyr) lyrics = lyr;
    }).catch(() => {});
    getMonitors().then((list) => {
      if (!disposed) monitors = list;
    }).catch(() => {});
    getCurrentPalette().then((p) => {
      if (!disposed) palette = p;
    }).catch(() => {});

    const unlistenPalettePromise = listen<ColorPalette>("echo://palette", (event) => {
      palette = event.payload;
    });
    const unlistenLyricsPromise = listen<LyricsTrack>("echo://lyrics", (event) => {
      lyrics = event.payload;
      lastScrolledLine = -1;
    });
    const unlistenLyricsCfgPromise = listen<LyricsConfig>("echo://lyrics-config", (event) => {
      lyricsConfig = event.payload;
    });

    let pollTick = 0;
    const endCheckTimer = window.setInterval(async () => {
      pollTick += 1;
      const snap = await getPlaybackState();
      if (snap.playbackError && !errorMsg) {
        errorMsg = snap.playbackError;
      }
      if (pollTick % 6 === 0 && isPlaying) {
        refreshResolverStatus();
      }
      if (snap.endedCount > lastEndedCount) {
        lastEndedCount = snap.endedCount;
        refreshResolverStatus();
        if (queue.length > 1) {
          await handleNext();
        } else {
          isStopped = true;
          applySnapshot(snap);
        }
      }
    }, 500);

    const unlistenPromise = listen<string>("echo://media-key", async (event) => {
      const action = event.payload;
      if (action === "play") {
        if (isStopped || !currentTrack) await handleTogglePlay();
        else applySnapshot(await setPlaying(true));
      } else if (action === "pause") applySnapshot(await setPlaying(false));
      else if (action === "toggle") await handleTogglePlay();
      else if (action === "next") await handleNext();
      else if (action === "previous") await handlePrev();
      else if (action === "stop") await handleStop();
    });

    const webview = getCurrentWebviewWindow();
    const unlistenDropPromise = webview.onDragDropEvent(async (event) => {
      if (event.payload.type === "over") {
        isDraggingOver = true;
      } else if (event.payload.type === "leave") {
        isDraggingOver = false;
      } else if (event.payload.type === "drop") {
        isDraggingOver = false;
        const tracks = await scanFiles(event.payload.paths);
        const idx = appendTracks(tracks);
        if (idx >= 0 && !isPlaying) {
          await playQueueIndex(idx);
        }
      }
    });

    const isEditable = (target: EventTarget | null) => {
      const el = target as HTMLElement | null;
      if (!el) return false;
      const tag = el.tagName;
      if (tag === "INPUT") {
        const inputType = (el as HTMLInputElement).type.toLowerCase();
        return inputType !== "range" && inputType !== "button" && inputType !== "checkbox" && inputType !== "radio";
      }
      return tag === "TEXTAREA" || tag === "SELECT" || el.isContentEditable;
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code === "Escape" && verciOpen) {
        e.preventDefault();
        exitVerciStage();
        return;
      }
      if (e.code === "Space" && !isEditable(e.target)) {
        e.preventDefault();
        e.stopPropagation();
        if (e.target instanceof HTMLElement && e.target.tagName === "BUTTON") {
          e.target.blur();
        }
        if (!e.repeat) {
          handleTogglePlay();
        }
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space" && !isEditable(e.target)) {
        e.preventDefault();
        e.stopPropagation();
      }
    };

    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp, true);

    return () => {
      disposed = true;
      window.clearInterval(endCheckTimer);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
      if (rafId) cancelAnimationFrame(rafId);
      if (lyricsRafId) cancelAnimationFrame(lyricsRafId);
      unlistenPromise.then((u) => u());
      unlistenDropPromise.then((u) => u());
      unlistenPalettePromise.then((u) => u());
      unlistenLyricsPromise.then((u) => u());
      unlistenLyricsCfgPromise.then((u) => u());
    };
  });
</script>

{#if verciOpen}
  <div class="verci-shell">
    <VerciStage
      theme={verciTheme}
      {lyrics}
      track={currentTrack}
      coverUrl={coverFor(currentTrack) ?? echoLogo}
      {palette}
      posMs={smoothPosMs}
      offsetMs={lyricsConfig.offsetMs}
      {isPlaying}
      {beat}
      {bass}
      {spectrum}
      isFullscreen={verciFullscreen}
      showClock={verciClock}
      oledDark={verciOled}
      onThemeChange={(t) => (verciTheme = t)}
      onOffsetDelta={(delta) => updateLyricsConfig({ offsetMs: lyricsConfig.offsetMs + delta })}
      onResetOffset={() => updateLyricsConfig({ offsetMs: 0 })}
      onToggleFullscreen={toggleVerciFullscreen}
      onToggleClock={() => (verciClock = !verciClock)}
      onToggleOledDark={() => (verciOled = !verciOled)}
      onExit={exitVerciStage}
    />
  </div>
{:else}
<div class="shell" class:drop-active={isDraggingOver}>
  <header class="topbar">
    <div class="brand">
      <img
        src={echoLogo}
        alt="Echo logo"
        class="brand-logo"
        style={`transform: scale(${1 + beat * 0.08})`}
      />
      <span>ECHO</span>
    </div>

    <form class="search-form" onsubmit={handleSearchSubmit}>
      <input
        type="search"
        bind:value={searchQuery}
        placeholder="Search any song, artist, or album (zero ads)..."
        aria-label="Search music"
      />
      <button class="search-btn" type="submit" disabled={isSearching}>
        {isSearching ? "Searching..." : "Search"}
      </button>
    </form>

    <div class="topbar-actions">
      <div class="resolver-wrap">
        <div class="glow-split">
          <button
            type="button"
            class="btn glow-toggle"
            class:glow-on={glowConfig.enabled}
            onclick={() => updateGlow({ enabled: !glowConfig.enabled })}
            title="Toggle fullscreen ambient edge glow"
          >
            <span
              class="glow-swatch"
              style={`background: linear-gradient(135deg, ${glowConfig.colorMode === "custom" ? glowConfig.customColor1 : (palette.hexes[0] ?? "#e85cff")}, ${glowConfig.colorMode === "custom" ? glowConfig.customColor2 : (palette.hexes[1] ?? "#5ce1ff")})`}
            ></span>
            {glowConfig.enabled ? "Glow ON" : "Glow"}
          </button>
          <button
            type="button"
            class="btn glow-caret"
            onclick={() => {
              showGlowMenu = !showGlowMenu;
              showLyricsMenu = false;
              showResolverMenu = false;
              showAudioMenu = false;
            }}
            title="Edge Glow Settings"
          >
            ⚙
          </button>
        </div>

        {#if showGlowMenu}
          <div class="resolver-popover glow-popover">
            <div class="pop-row">
              <strong>Echo Edge Glow</strong>
              <button
                type="button"
                class="mini-switch"
                class:on={glowConfig.enabled}
                onclick={() => updateGlow({ enabled: !glowConfig.enabled })}
              >
                {glowConfig.enabled ? "ON" : "OFF"}
              </button>
            </div>

            <div class="pop-field">
              <span>Animation</span>
              <div class="mode-pills">
                <button
                  type="button"
                  class:active={glowConfig.reactMode === "pulse"}
                  onclick={() => updateGlow({ reactMode: "pulse" })}
                >
                  Audio
                </button>
                <button
                  type="button"
                  class:active={glowConfig.reactMode === "orbit"}
                  onclick={() => updateGlow({ reactMode: "orbit" })}
                >
                  Orbit
                </button>
                <button
                  type="button"
                  class:active={glowConfig.reactMode === "spectrum"}
                  onclick={() => updateGlow({ reactMode: "spectrum" })}
                >
                  Spectrum
                </button>
                <button
                  type="button"
                  class:active={glowConfig.reactMode === "breathe"}
                  onclick={() => updateGlow({ reactMode: "breathe" })}
                >
                  Breathe
                </button>
              </div>
            </div>

            <div class="pop-field">
              <div class="pop-row">
                <span>Colors</span>
                <div class="color-mode-tabs">
                  <button
                    type="button"
                    class:active={glowConfig.colorMode === "album"}
                    onclick={() => updateGlow({ colorMode: "album" })}
                  >
                    Album
                  </button>
                  <button
                    type="button"
                    class:active={glowConfig.colorMode === "custom"}
                    onclick={() => updateGlow({ colorMode: "custom" })}
                  >
                    2 Colors
                  </button>
                </div>
              </div>

              {#if glowConfig.colorMode === "custom"}
                <div class="custom-color-row">
                  <label class="color-dot-wrap" title="Primary Glow Color">
                    <input
                      type="color"
                      value={glowConfig.customColor1}
                      oninput={(e) =>
                        updateGlow({ customColor1: (e.target as HTMLInputElement).value })}
                    />
                    <span>Primary</span>
                  </label>
                  <label class="color-dot-wrap" title="Secondary Glow Color">
                    <input
                      type="color"
                      value={glowConfig.customColor2}
                      oninput={(e) =>
                        updateGlow({ customColor2: (e.target as HTMLInputElement).value })}
                    />
                    <span>Accent</span>
                  </label>
                  <div class="preset-dots">
                    <button
                      type="button"
                      class="preset-dot"
                      style="background: linear-gradient(135deg, #ff3b30, #ff9500)"
                      title="Crimson Amber"
                      onclick={() => updateGlow({ customColor1: "#ff3b30", customColor2: "#ff9500" })}
                    ></button>
                    <button
                      type="button"
                      class="preset-dot"
                      style="background: linear-gradient(135deg, #f59e0b, #fde047)"
                      title="Warm Gold"
                      onclick={() => updateGlow({ customColor1: "#f59e0b", customColor2: "#fde047" })}
                    ></button>
                    <button
                      type="button"
                      class="preset-dot"
                      style="background: linear-gradient(135deg, #38bdf8, #818cf8)"
                      title="Ice Blue"
                      onclick={() => updateGlow({ customColor1: "#38bdf8", customColor2: "#818cf8" })}
                    ></button>
                    <button
                      type="button"
                      class="preset-dot"
                      style="background: linear-gradient(135deg, #e85cff, #5ce1ff)"
                      title="Echo Neon"
                      onclick={() => updateGlow({ customColor1: "#e85cff", customColor2: "#5ce1ff" })}
                    ></button>
                  </div>
                </div>
              {:else}
                <div class="swatches">
                  {#each palette.hexes as hex}
                    <span class="swatch" style={`background:${hex}`} title={hex}></span>
                  {/each}
                </div>
              {/if}
            </div>

            <label class="pop-slider">
              <div class="pop-row">
                <span>Brightness</span>
                <strong>{Math.round(glowConfig.intensity * 100)}%</strong>
              </div>
              <input
                class="slider"
                type="range"
                min="0.15"
                max="1.0"
                step="0.02"
                value={glowConfig.intensity}
                oninput={(e) =>
                  updateGlow({ intensity: Number((e.target as HTMLInputElement).value) })}
              />
            </label>

            <label class="pop-slider">
              <div class="pop-row">
                <span>Size (Rim)</span>
                <strong>{Math.round(glowConfig.thickness * 100)}%</strong>
              </div>
              <input
                class="slider"
                type="range"
                min="0.05"
                max="1.0"
                step="0.02"
                value={glowConfig.thickness}
                oninput={(e) =>
                  updateGlow({ thickness: Number((e.target as HTMLInputElement).value) })}
              />
            </label>

            <label class="pop-slider">
              <div class="pop-row">
                <span>Blur (Bloom)</span>
                <strong>{Math.round(glowConfig.blur * 100)}%</strong>
              </div>
              <input
                class="slider"
                type="range"
                min="0.05"
                max="1.0"
                step="0.02"
                value={glowConfig.blur}
                oninput={(e) =>
                  updateGlow({ blur: Number((e.target as HTMLInputElement).value) })}
              />
            </label>

            {#if monitors.length > 1}
              <label class="pop-field">
                <span>Display</span>
                <select
                  class="monitor-select"
                  value={glowConfig.monitorIndex}
                  onchange={(e) =>
                    updateGlow({ monitorIndex: Number((e.target as HTMLSelectElement).value) })}
                >
                  {#each monitors as m (m.index)}
                    <option value={m.index}>{m.name}</option>
                  {/each}
                </select>
              </label>
            {/if}
          </div>
        {/if}
      </div>

      <div class="resolver-wrap">
        <div class="glow-split">
          <button
            type="button"
            class="btn glow-toggle"
            class:glow-on={lyricsConfig.enabled}
            onclick={() => updateLyricsConfig({ enabled: !lyricsConfig.enabled })}
            title="Toggle floating desktop synced lyrics overlay"
          >
            {lyricsConfig.enabled ? "Lyrics ON" : "Lyrics"}
          </button>
          <button
            type="button"
            class="btn glow-caret"
            onclick={() => {
              showLyricsMenu = !showLyricsMenu;
              showGlowMenu = false;
              showResolverMenu = false;
              showAudioMenu = false;
            }}
            title="Floating Lyrics Settings"
          >
            ⚙
          </button>
        </div>

        {#if showLyricsMenu}
          <div class="resolver-popover glow-popover">
            <div class="pop-row">
              <strong>Echo Floating Lyrics</strong>
              <button
                type="button"
                class="mini-switch"
                class:on={lyricsConfig.enabled}
                onclick={() => updateLyricsConfig({ enabled: !lyricsConfig.enabled })}
              >
                {lyricsConfig.enabled ? "ON" : "OFF"}
              </button>
            </div>

            <div class="pop-row">
              <span>Click-Through Lock</span>
              <button
                type="button"
                class="mini-switch"
                class:on={lyricsConfig.clickThrough}
                onclick={() => updateLyricsConfig({ clickThrough: !lyricsConfig.clickThrough })}
              >
                {lyricsConfig.clickThrough ? "LOCKED" : "DRAG"}
              </button>
            </div>

            <label class="pop-slider">
              <div class="pop-row">
                <span>Text Size</span>
                <strong>{Math.round(lyricsConfig.fontScale * 100)}%</strong>
              </div>
              <input
                class="slider"
                type="range"
                min="0.7"
                max="1.5"
                step="0.05"
                value={lyricsConfig.fontScale}
                oninput={(e) =>
                  updateLyricsConfig({ fontScale: Number((e.target as HTMLInputElement).value) })}
              />
            </label>

            <label class="pop-slider">
              <div class="pop-row">
                <span>Glass Opacity</span>
                <strong>{Math.round(lyricsConfig.opacity * 100)}%</strong>
              </div>
              <input
                class="slider"
                type="range"
                min="0.25"
                max="0.96"
                step="0.02"
                value={lyricsConfig.opacity}
                oninput={(e) =>
                  updateLyricsConfig({ opacity: Number((e.target as HTMLInputElement).value) })}
              />
            </label>

            <div class="pop-field">
              <span>Verci Cinema Theme</span>
              <div class="mode-pills">
                <button type="button" onclick={() => openVerciStage("constellation")}>Stars</button>
                <button type="button" onclick={() => openVerciStage("editorial")}>Type</button>
                <button type="button" onclick={() => openVerciStage("messages")}>Chat</button>
                <button type="button" onclick={() => { openVerciStage(); toggleVerciFullscreen(); }}>Full</button>
              </div>
            </div>

            <div class="pop-field">
              <div class="pop-row">
                <span>Sync Offset</span>
                <strong>{lyricsConfig.offsetMs >= 0 ? `+${lyricsConfig.offsetMs}` : lyricsConfig.offsetMs} ms</strong>
              </div>
              <div class="pop-actions">
                <button type="button" class="btn" onclick={() => updateLyricsConfig({ offsetMs: lyricsConfig.offsetMs - 250 })}>-0.25s</button>
                <button type="button" class="btn" onclick={() => updateLyricsConfig({ offsetMs: 0 })}>Reset</button>
                <button type="button" class="btn" onclick={() => updateLyricsConfig({ offsetMs: lyricsConfig.offsetMs + 250 })}>+0.25s</button>
              </div>
            </div>
          </div>
        {/if}
      </div>

      <div class="resolver-wrap">
        <button
          type="button"
          class="btn status-btn"
          onclick={() => {
            showResolverMenu = !showResolverMenu;
            showGlowMenu = false;
            showLyricsMenu = false;
            showAudioMenu = false;
          }}
        >
          <span class="dot ok"></span>
          {resolverStatus ? formatBytes(resolverStatus.cacheBytes) : "Cache"}
        </button>

        {#if showResolverMenu}
          <div class="resolver-popover">
            <div class="pop-row">
              <span>Streamer</span>
              <strong>Pure Rust (Direct)</strong>
            </div>
            <div class="pop-row">
              <span>Cached Tracks</span>
              <strong>{resolverStatus?.cacheFiles ?? 0} ({formatBytes(resolverStatus?.cacheBytes ?? 0)})</strong>
            </div>
            <div class="pop-actions">
              <button class="btn" onclick={handleClearCache}>Clear Cache</button>
            </div>
          </div>
        {/if}
      </div>

      <button class="btn" onclick={handleAddFiles}>+ Files</button>
      <button class="btn" onclick={handleAddFolder}>+ Folder</button>
      <button class="btn btn-accent" onclick={handlePlayDemo}>Demo</button>
    </div>
  </header>

  <main class="workspace">
    <aside class="queue-panel">
      <div class="panel-header">
        <h2>Queue</h2>
        <span>{queue.length} tracks</span>
      </div>

      {#if queue.length === 0}
        <div class="empty-queue">
          <p>
            Search for <strong>any song</strong> above to pull &amp; play ad-free, or drop local MP3/FLAC/WAV files here.
          </p>
        </div>
      {:else}
        <ul class="track-list">
          {#each queue as track, i (track.id)}
            <li>
              <button
                class="track-row"
                class:active={currentTrack?.id === track.id}
                onclick={() => playQueueIndex(i)}
              >
                <span class="track-idx">{i + 1}</span>
                <div class="track-meta">
                  <div class="track-title">{track.title}</div>
                  <div class="track-artist">{track.artist}</div>
                </div>
                <span class="track-dur">{formatMs(track.durationMs)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </aside>

    <section class="stage">
      <div class="stage-tabs">
        <button
          type="button"
          class="tab-btn"
          class:active={activeTab === "discover"}
          onclick={() => (activeTab = "discover")}
        >
          Discover &amp; Search
        </button>
        <button
          type="button"
          class="tab-btn"
          class:active={activeTab === "stage"}
          onclick={() => (activeTab = "stage")}
        >
          Now Playing &amp; Visualizer
        </button>
        <button
          type="button"
          class="tab-btn"
          class:active={activeTab === "lyrics"}
          onclick={() => (activeTab = "lyrics")}
        >
          Synced Lyrics
        </button>
      </div>

      {#if errorMsg}
        <div class="error-banner">{errorMsg}</div>
      {/if}

      {#if isBuffering}
        <div class="buffering-banner">{bufferingLabel}</div>
      {/if}

      {#if activeTab === "discover"}
        <div class="discover-view">
          {#if isSearching}
            <div class="discover-empty">Searching music catalog...</div>
          {:else if searchResults.length === 0}
            <div class="discover-empty">
              <img src={echoLogo} alt="Echo" class="hero-logo" />
              <h3>Play Any Song On Demand — Zero Ads</h3>
              <p>
                Type any song or artist in the search bar above. Echo resolves the studio audio stream directly in Rust and caches replays locally.
              </p>
            </div>
          {:else}
            <ul class="search-results">
              {#each searchResults as track (track.id)}
                <li class="result-row">
                  <img
                    class="result-art"
                    src={coverFor(track) ?? echoLogo}
                    alt={track.title}
                    referrerpolicy="no-referrer"
                    onerror={(e) => {
                      const img = e.currentTarget as HTMLImageElement;
                      if (img.src !== echoLogo) img.src = echoLogo;
                    }}
                  />
                  <div class="result-info">
                    <div class="result-title">
                      {track.title}
                      {#if track.cached}
                        <span class="badge-cached">Cached</span>
                      {/if}
                    </div>
                    <div class="result-sub">{track.artist} · {track.album}</div>
                  </div>
                  <span class="result-dur">{formatMs(track.durationMs)}</span>
                  <div class="result-actions">
                    <button class="btn" onclick={() => handleQueueSearchResult(track)}>+ Queue</button>
                    <button class="btn btn-accent" onclick={() => handlePlaySearchResult(track)}>Play</button>
                  </div>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {:else if activeTab === "stage"}
        <div class="now-playing-card">
          <div
            class="art-frame"
            style={`box-shadow: 0 0 ${24 + bass * 44}px ${palette.hexes[0] ?? "#7c5cff"}66, 0 0 ${12 + beat * 32}px ${palette.hexes[1] ?? "#5ce1ff"}55`}
          >
            <img
              src={coverFor(currentTrack) ?? echoLogo}
              alt="Album art"
              referrerpolicy="no-referrer"
              onerror={(e) => {
                const img = e.currentTarget as HTMLImageElement;
                if (img.src !== echoLogo) img.src = echoLogo;
              }}
            />
          </div>

          <div class="track-details">
            <div class="eyebrow">
              {isBuffering
                ? "BUFFERING"
                : isPlaying
                  ? "PLAYING"
                  : currentTrack
                    ? "PAUSED"
                    : "READY"}
              · {sampleRate} Hz
              {#if currentTrack}
                · {currentTrack.source.toUpperCase()}
              {/if}
            </div>
            <h1>{currentTrack?.title ?? "No Track Selected"}</h1>
            <p class="subtitle">
              {currentTrack
                ? `${currentTrack.artist} — ${currentTrack.album}`
                : "Search any song or add local audio"}
            </p>

            <div class="meters">
              <div class="meter">
                <span>Sub</span>
                <div class="bar"><div style={`width: ${(subBass * 100).toFixed(1)}%`}></div></div>
              </div>
              <div class="meter">
                <span>Bass</span>
                <div class="bar"><div style={`width: ${(bass * 100).toFixed(1)}%`}></div></div>
              </div>
              <div class="meter">
                <span>Mid</span>
                <div class="bar"><div style={`width: ${(mid * 100).toFixed(1)}%`}></div></div>
              </div>
              <div class="meter">
                <span>High</span>
                <div class="bar"><div style={`width: ${(high * 100).toFixed(1)}%`}></div></div>
              </div>
              <div class="meter beat-meter">
                <span>Beat</span>
                <div
                  class="beat-dot"
                  style={`opacity: ${0.2 + beat * 0.8}; transform: scale(${0.8 + beat * 0.5})`}
                ></div>
              </div>
            </div>

            {#if lyrics && lyrics.lines.length > 0 && activeLyricIndex >= 0}
              <button
                type="button"
                class="lyric-mini-bar"
                onclick={() => (activeTab = "lyrics")}
                title="Open full synced lyrics view"
              >
                <span class="lyric-mini-dot"></span>
                <span class="lyric-mini-text">{lyrics.lines[activeLyricIndex]?.text}</span>
              </button>
            {/if}
          </div>
        </div>

        <div class="spectrum-box">
          <canvas bind:this={canvasEl}></canvas>
        </div>
      {:else}
        <div
          class="lyrics-stage"
          style={`--lyr-c1: ${palette.hexes[0] ?? "#e85cff"}; --lyr-c2: ${palette.hexes[1] ?? "#5ce1ff"}`}
        >
          <div class="lyrics-header">
            <div class="lyrics-meta">
              <span class="badge-cached">
                {lyrics?.syncMode === "word"
                  ? "WORD SYNCED"
                  : lyrics?.syncMode === "line"
                    ? "KINETIC SYNC"
                    : lyrics?.syncMode === "plain"
                      ? "PLAIN LYRICS"
                      : "NO LYRICS"}
              </span>
              {#if lyrics && lyrics.source !== "None"}
                <span class="lyrics-source">via {lyrics.source}</span>
              {/if}
            </div>
            <div class="lyrics-tools">
              <button
                type="button"
                class="btn btn-accent"
                onclick={() => openVerciStage()}
                title="Launch Verci fullscreen kinetic stage"
              >
                Verci Stage
              </button>
              <button
                type="button"
                class="btn"
                onclick={() => updateLyricsConfig({ offsetMs: lyricsConfig.offsetMs - 250 })}
                title="Lyrics earlier (-250ms)"
              >
                -0.25s
              </button>
              <span class="lyrics-offset">
                {lyricsConfig.offsetMs >= 0 ? `+${lyricsConfig.offsetMs}` : lyricsConfig.offsetMs}ms
              </span>
              <button
                type="button"
                class="btn"
                onclick={() => updateLyricsConfig({ offsetMs: lyricsConfig.offsetMs + 250 })}
                title="Lyrics later (+250ms)"
              >
                +0.25s
              </button>
              <button
                type="button"
                class="btn"
                onclick={() => updateLyricsConfig({ enabled: !lyricsConfig.enabled })}
              >
                {lyricsConfig.enabled ? "Float ON" : "Pop Out"}
              </button>
              <button
                type="button"
                class="btn"
                onclick={handleRefreshLyrics}
                disabled={!currentTrack || isLoadingLyrics}
              >
                {isLoadingLyrics ? "Syncing..." : "Refresh"}
              </button>
            </div>
          </div>

          <div class="lyrics-scroll" bind:this={lyricsScrollEl}>
            {#if !currentTrack}
              <div class="lyrics-empty">Play any track or click Demo to start synced lyrics.</div>
            {:else if !lyrics || lyrics.lines.length === 0}
              <div class="lyrics-empty">
                No lyrics found for <strong>{currentTrack.title}</strong>. Try Refresh or place a matching <code>.lrc</code> file alongside local tracks.
              </div>
            {:else if lyrics.syncMode === "plain"}
              {#each lyrics.lines as line, idx (idx)}
                <p class="lyric-line plain">{line.text}</p>
              {/each}
            {:else}
              {@const effPos = Math.max(0, smoothPosMs + 80 - lyricsConfig.offsetMs)}
              {#each lyrics.lines as line, idx (idx)}
                {@const isActive = idx === activeLyricIndex}
                {@const isPast = activeLyricIndex >= 0 && idx < activeLyricIndex}
                <button
                  type="button"
                  data-line-idx={idx}
                  class="lyric-line"
                  class:active={isActive}
                  class:past={isPast}
                  onclick={() => jumpToLyricLine(line.startMs)}
                >
                  {#if line.words.length === 0}
                    <span class="lyric-interlude">{line.text}</span>
                  {:else}
                    {#each line.words as word, wi (wi)}
                      {@const wp = isActive ? wordSweepProgress(word, effPos) : isPast ? 1 : 0}
                      {@const midPulse = wp > 0.01 && wp < 0.99 ? Math.sin(wp * Math.PI) : 0}
                      <span
                        class="lyric-word"
                        style={`--wp: ${(wp * 100).toFixed(1)}%; --wlift: ${(-2.5 * midPulse).toFixed(2)}px; --wglow: ${isActive && midPulse > 0 ? (0.45 + beat * 0.4).toFixed(2) : isActive && wp >= 1 ? "0.2" : "0"}`}
                      >
                        {word.text}
                      </span>
                    {/each}
                  {/if}
                </button>
              {/each}
            {/if}
          </div>
        </div>
      {/if}
    </section>
  </main>

  <footer class="player-dock">
    <div class="seek-row">
      <span class="time">{formatMs(positionMs)}</span>
      <input
        class="slider seek-slider"
        type="range"
        min="0"
        max={Math.max(1, durationMs)}
        value={Math.min(positionMs, Math.max(1, durationMs))}
        oninput={handleSeekInput}
        onchange={handleSeekCommit}
        disabled={!currentTrack}
      />
      <span class="time">{formatMs(durationMs)}</span>
    </div>

    <div class="controls-row">
      <div class="dock-left">
        {#if currentTrack}
          <img
            class="mini-art"
            src={coverFor(currentTrack) ?? echoLogo}
            alt=""
            referrerpolicy="no-referrer"
            onerror={(e) => {
              const img = e.currentTarget as HTMLImageElement;
              if (img.src !== echoLogo) img.src = echoLogo;
            }}
          />
        {/if}
        <div class="mini-meta">
          <span class="mini-title">{currentTrack?.title ?? "Idle"}</span>
          {#if currentTrack}
            <span class="mini-artist">{currentTrack.artist}</span>
          {/if}
        </div>
      </div>

      <div class="transport">
        <button class="icon-btn" onclick={handlePrev} title="Previous">⏮</button>
        <button class="play-btn" onclick={handleTogglePlay} title="Play / Pause (Space)">
          {isPlaying ? "⏸" : "▶"}
        </button>
        <button class="icon-btn" onclick={handleNext} title="Next">⏭</button>
        <button class="icon-btn" onclick={handleStop} title="Stop">⏹</button>
      </div>

      <div class="volume-box">
        <div class="audio-wrap">
          <button
            class="btn audio-btn"
            onclick={() => {
              showAudioMenu = !showAudioMenu;
              showGlowMenu = false;
              showLyricsMenu = false;
              showResolverMenu = false;
              if (showAudioMenu) refreshAudioDevices();
            }}
            title="Audio Output Device"
          >
            🔊
          </button>

          {#if showAudioMenu}
            <div class="resolver-popover audio-popover">
              <div class="pop-row">
                <strong>Audio Output</strong>
                <button class="mini-switch" onclick={() => selectAudioDevice(preferredDevice)}>
                  Reconnect
                </button>
              </div>
              <button
                class="device-item"
                class:active={preferredDevice === null}
                onclick={() => selectAudioDevice(null)}
              >
                Auto (Windows Default)
              </button>
              {#each audioDevices as dev (dev.name)}
                <button
                  class="device-item"
                  class:active={dev.isActive && preferredDevice === dev.name}
                  onclick={() => selectAudioDevice(dev.name)}
                >
                  <span>{dev.name}</span>
                  {#if dev.isActive}
                    <span class="badge-cached">Active</span>
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>
        <span>Vol</span>
        <input
          class="slider vol-slider"
          type="range"
          min="0"
          max="1"
          step="0.01"
          value={volume}
          oninput={handleVolumeInput}
        />
      </div>
    </div>
  </footer>
</div>
{/if}

<style>
  .verci-shell {
    width: 100%;
    height: 100%;
    padding: 0;
  }

  .shell {
    display: grid;
    grid-template-rows: 60px 1fr 98px;
    height: 100%;
    padding: 12px 16px;
    gap: 12px;
    transition: outline 0.15s ease;
  }

  .shell.drop-active {
    outline: 2px dashed #5ce1ff;
    outline-offset: -6px;
  }

  .topbar {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 16px;
    padding: 0 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.08);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 700;
    letter-spacing: 0.16em;
    font-size: 0.95rem;
  }

  .brand-logo {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    object-fit: cover;
    box-shadow: 0 2px 10px rgba(124, 92, 255, 0.35);
    transition: transform 0.06s linear;
  }

  .search-form {
    display: flex;
    gap: 8px;
    max-width: 520px;
    width: 100%;
    justify-self: center;
  }

  .search-form input {
    flex: 1;
    padding: 7px 12px;
    border-radius: 9px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(0, 0, 0, 0.32);
    color: #f4f4f8;
    font: inherit;
    font-size: 0.85rem;
    outline: none;
  }

  .search-form input:focus {
    border-color: #7c5cff;
  }

  .search-btn {
    padding: 7px 14px;
    border-radius: 9px;
    font-size: 0.84rem;
    font-weight: 600;
    background: rgba(124, 92, 255, 0.25);
    border: 1px solid rgba(124, 92, 255, 0.5);
  }

  .search-btn:hover:not(:disabled) {
    background: rgba(124, 92, 255, 0.4);
  }

  .topbar-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .resolver-wrap {
    position: relative;
  }

  .status-btn {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #f59e0b;
  }

  .dot.ok {
    background: #22c55e;
    box-shadow: 0 0 8px rgba(34, 197, 94, 0.7);
  }

  .resolver-popover {
    position: absolute;
    right: 0;
    top: calc(100% + 8px);
    width: 245px;
    padding: 12px;
    border-radius: 12px;
    background: #141422;
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.55);
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 0.8rem;
  }

  .pop-row {
    display: flex;
    justify-content: space-between;
    color: #c4c6d8;
  }

  .pop-actions {
    display: flex;
    gap: 8px;
    margin-top: 4px;
  }

  .glow-split {
    display: flex;
    align-items: center;
  }

  .glow-toggle {
    display: flex;
    align-items: center;
    gap: 7px;
    border-top-right-radius: 0;
    border-bottom-right-radius: 0;
  }

  .glow-toggle.glow-on {
    background: rgba(124, 92, 255, 0.28);
    border-color: rgba(124, 92, 255, 0.65);
    color: #f4f4f8;
    font-weight: 600;
  }

  .glow-caret {
    border-top-left-radius: 0;
    border-bottom-left-radius: 0;
    border-left: none;
    padding: 7px 8px;
  }

  .glow-swatch {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .color-mode-tabs {
    display: flex;
    gap: 4px;
  }

  .color-mode-tabs button {
    padding: 2px 8px;
    border-radius: 6px;
    font-size: 0.72rem;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.1);
    color: #c4c6d8;
  }

  .color-mode-tabs button.active {
    background: rgba(124, 92, 255, 0.3);
    border-color: rgba(124, 92, 255, 0.65);
    color: #f4f4f8;
    font-weight: 600;
  }

  .custom-color-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .color-dot-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.72rem;
    color: #c4c6d8;
    cursor: pointer;
  }

  .color-dot-wrap input[type="color"] {
    width: 24px;
    height: 24px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: transparent;
    cursor: pointer;
    overflow: hidden;
  }

  .color-dot-wrap input[type="color"]::-webkit-color-swatch-wrapper {
    padding: 0;
  }

  .color-dot-wrap input[type="color"]::-webkit-color-swatch {
    border: 1px solid rgba(255, 255, 255, 0.35);
    border-radius: 50%;
  }

  .preset-dots {
    display: flex;
    gap: 5px;
  }

  .preset-dot {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.35);
    cursor: pointer;
  }

  .glow-popover {
    width: 288px;
    gap: 10px;
  }

  .mini-switch {
    padding: 2px 9px;
    border-radius: 999px;
    font-size: 0.72rem;
    font-weight: 600;
    background: rgba(255, 255, 255, 0.1);
  }

  .mini-switch.on {
    background: #22c55e;
    color: #09090f;
  }

  .pop-field,
  .pop-slider {
    display: flex;
    flex-direction: column;
    gap: 5px;
    color: #c4c6d8;
  }

  .mode-pills {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 5px;
  }

  .mode-pills button {
    padding: 5px 6px;
    border-radius: 7px;
    font-size: 0.75rem;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.08);
  }

  .mode-pills button.active {
    background: rgba(124, 92, 255, 0.3);
    border-color: rgba(124, 92, 255, 0.65);
    color: #f4f4f8;
    font-weight: 600;
  }

  .monitor-select {
    background: #0d0d17;
    color: #f4f4f8;
    border: 1px solid rgba(255, 255, 255, 0.15);
    border-radius: 7px;
    padding: 5px 8px;
    font: inherit;
    font-size: 0.78rem;
  }

  .swatches {
    display: flex;
    gap: 6px;
  }

  .swatch {
    flex: 1;
    height: 16px;
    border-radius: 5px;
    border: 1px solid rgba(255, 255, 255, 0.18);
  }

  .pop-actions .btn {
    flex: 1;
    text-align: center;
  }

  .btn {
    padding: 7px 11px;
    border-radius: 9px;
    font-size: 0.82rem;
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid rgba(255, 255, 255, 0.1);
    transition: background 0.15s ease;
  }

  .btn:hover {
    background: rgba(255, 255, 255, 0.14);
  }

  .btn-accent {
    background: linear-gradient(135deg, rgba(217, 70, 239, 0.8), rgba(56, 189, 248, 0.8));
    border-color: transparent;
    font-weight: 600;
  }

  .workspace {
    display: grid;
    grid-template-columns: 290px 1fr;
    gap: 12px;
    min-height: 0;
  }

  .queue-panel,
  .stage {
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid rgba(255, 255, 255, 0.08);
    min-height: 0;
  }

  .queue-panel {
    display: flex;
    flex-direction: column;
    padding: 14px;
  }

  .panel-header {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-bottom: 10px;
  }

  .panel-header h2 {
    font-size: 0.95rem;
    font-weight: 600;
  }

  .panel-header span {
    font-size: 0.76rem;
    color: #9ca3af;
  }

  .empty-queue {
    flex: 1;
    display: grid;
    place-items: center;
    text-align: center;
    padding: 20px;
    color: #9ca3af;
    font-size: 0.84rem;
    line-height: 1.5;
  }

  .track-list {
    list-style: none;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .track-row {
    width: 100%;
    display: grid;
    grid-template-columns: 24px 1fr auto;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-radius: 10px;
    text-align: left;
  }

  .track-row:hover {
    background: rgba(255, 255, 255, 0.06);
  }

  .track-row.active {
    background: rgba(124, 92, 255, 0.22);
    border: 1px solid rgba(124, 92, 255, 0.45);
  }

  .track-idx,
  .track-dur {
    font-size: 0.75rem;
    color: #9ca3af;
  }

  .track-meta {
    min-width: 0;
  }

  .track-title {
    font-size: 0.86rem;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .track-artist {
    font-size: 0.75rem;
    color: #9ca3af;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .stage {
    display: flex;
    flex-direction: column;
    padding: 16px 20px;
    gap: 14px;
  }

  .stage-tabs {
    display: flex;
    gap: 8px;
  }

  .tab-btn {
    padding: 6px 13px;
    border-radius: 999px;
    font-size: 0.8rem;
    color: #a1a1b5;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.07);
  }

  .tab-btn.active {
    color: #f4f4f8;
    background: rgba(124, 92, 255, 0.25);
    border-color: rgba(124, 92, 255, 0.55);
    font-weight: 600;
  }

  .error-banner {
    padding: 10px 14px;
    border-radius: 10px;
    background: rgba(239, 68, 68, 0.16);
    border: 1px solid rgba(239, 68, 68, 0.4);
    color: #fecaca;
    font-size: 0.83rem;
  }

  .buffering-banner {
    padding: 8px 14px;
    border-radius: 10px;
    background: rgba(56, 189, 248, 0.14);
    border: 1px solid rgba(56, 189, 248, 0.35);
    color: #bae6fd;
    font-size: 0.82rem;
  }

  .discover-view {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .discover-empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 10px;
    color: #a1a1b5;
    padding: 20px;
  }

  .discover-empty h3 {
    color: #f4f4f8;
    font-size: 1.15rem;
  }

  .discover-empty p {
    max-width: 440px;
    font-size: 0.88rem;
    line-height: 1.5;
  }

  .hero-logo {
    width: 78px;
    height: 78px;
    border-radius: 20px;
    object-fit: cover;
    box-shadow: 0 8px 30px rgba(217, 70, 239, 0.25);
  }

  .search-results {
    list-style: none;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-right: 4px;
  }

  .result-row {
    display: grid;
    grid-template-columns: 48px 1fr auto auto;
    align-items: center;
    gap: 12px;
    padding: 8px 10px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.05);
  }

  .result-row:hover {
    background: rgba(255, 255, 255, 0.07);
  }

  .result-art {
    width: 48px;
    height: 48px;
    border-radius: 9px;
    object-fit: cover;
  }

  .result-info {
    min-width: 0;
  }

  .result-title {
    font-size: 0.9rem;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .badge-cached {
    font-size: 0.68rem;
    padding: 2px 7px;
    border-radius: 999px;
    background: rgba(34, 197, 94, 0.18);
    color: #86efac;
    font-weight: 500;
  }

  .result-sub {
    font-size: 0.78rem;
    color: #9ca3af;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .result-dur {
    font-size: 0.78rem;
    color: #9ca3af;
    font-variant-numeric: tabular-nums;
  }

  .result-actions {
    display: flex;
    gap: 6px;
  }

  .now-playing-card {
    display: flex;
    align-items: center;
    gap: 24px;
  }

  .art-frame {
    width: 170px;
    height: 170px;
    flex-shrink: 0;
    border-radius: 18px;
    overflow: hidden;
    background: #141422;
    border: 1px solid rgba(255, 255, 255, 0.12);
    transition: box-shadow 0.07s linear;
  }

  .art-frame img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .track-details {
    flex: 1;
    min-width: 0;
  }

  .eyebrow {
    font-size: 0.72rem;
    letter-spacing: 0.12em;
    color: #5ce1ff;
    margin-bottom: 6px;
    font-weight: 600;
  }

  .track-details h1 {
    font-size: 1.55rem;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-bottom: 6px;
  }

  .subtitle {
    color: #a1a1b5;
    font-size: 0.9rem;
    margin-bottom: 18px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .meters {
    display: grid;
    grid-template-columns: repeat(4, 1fr) 56px;
    gap: 10px;
    align-items: center;
  }

  .meter {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 0.72rem;
    color: #9ca3af;
  }

  .bar {
    height: 6px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }

  .bar > div {
    height: 100%;
    background: linear-gradient(90deg, #e85cff, #5ce1ff);
  }

  .beat-meter {
    align-items: center;
  }

  .beat-dot {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #5ce1ff;
    box-shadow: 0 0 12px #5ce1ff;
  }

  .spectrum-box {
    flex: 1;
    min-height: 140px;
    border-radius: 14px;
    padding: 12px;
    background: rgba(0, 0, 0, 0.25);
    border: 1px solid rgba(255, 255, 255, 0.06);
  }

  .spectrum-box canvas {
    width: 100%;
    height: 100%;
    display: block;
  }

  .player-dock {
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.045);
    border: 1px solid rgba(255, 255, 255, 0.09);
    padding: 10px 18px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }

  .seek-row {
    display: grid;
    grid-template-columns: 42px 1fr 42px;
    align-items: center;
    gap: 10px;
  }

  .time {
    font-size: 0.75rem;
    color: #a1a1b5;
    font-variant-numeric: tabular-nums;
  }

  .controls-row {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
  }

  .dock-left {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .mini-art {
    width: 34px;
    height: 34px;
    border-radius: 7px;
    object-fit: cover;
    flex-shrink: 0;
  }

  .mini-meta {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .mini-title {
    font-size: 0.82rem;
    color: #d4d4e4;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mini-artist {
    font-size: 0.72rem;
    color: #9ca3af;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .transport {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .icon-btn {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: rgba(255, 255, 255, 0.06);
  }

  .icon-btn:hover {
    background: rgba(255, 255, 255, 0.14);
  }

  .play-btn {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #e85cff, #5ce1ff);
    color: #09090f;
    font-weight: 700;
    font-size: 1rem;
  }

  .volume-box {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    font-size: 0.78rem;
    color: #9ca3af;
  }

  .slider {
    accent-color: #7c5cff;
    cursor: pointer;
  }

  .vol-slider {
    width: 100px;
  }

  .audio-wrap {
    position: relative;
  }

  .audio-btn {
    padding: 4px 8px;
    font-size: 0.85rem;
  }

  .audio-popover {
    top: auto;
    bottom: calc(100% + 10px);
    right: 0;
    width: 280px;
  }

  .device-item {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 8px;
    border-radius: 7px;
    text-align: left;
    font-size: 0.78rem;
    color: #d4d4e4;
    background: rgba(255, 255, 255, 0.04);
  }

  .device-item:hover {
    background: rgba(255, 255, 255, 0.1);
  }

  .device-item.active {
    background: rgba(124, 92, 255, 0.25);
    border: 1px solid rgba(124, 92, 255, 0.5);
  }

  .lyric-mini-bar {
    margin-top: 10px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    max-width: 100%;
    padding: 6px 12px;
    border-radius: 999px;
    background: rgba(124, 92, 255, 0.14);
    border: 1px solid rgba(124, 92, 255, 0.35);
    color: #eef1ff;
    font-size: 0.8rem;
    text-align: left;
  }

  .lyric-mini-bar:hover {
    background: rgba(124, 92, 255, 0.25);
  }

  .lyric-mini-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #5ce1ff;
    box-shadow: 0 0 8px rgba(92, 225, 255, 0.85);
    flex-shrink: 0;
  }

  .lyric-mini-text {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .lyrics-stage {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-radius: 14px;
    padding: 14px 18px;
    background:
      radial-gradient(circle at 20% 20%, rgba(232, 92, 255, 0.08), transparent 55%),
      radial-gradient(circle at 80% 80%, rgba(92, 225, 255, 0.08), transparent 55%),
      rgba(0, 0, 0, 0.28);
    border: 1px solid rgba(255, 255, 255, 0.08);
  }

  .lyrics-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .lyrics-meta,
  .lyrics-tools {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .lyrics-source,
  .lyrics-offset {
    font-size: 0.76rem;
    color: #9ca3af;
  }

  .lyrics-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 28px 14px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    scroll-behavior: smooth;
  }

  .lyrics-empty {
    margin: auto;
    text-align: center;
    color: #9ca3af;
    font-size: 0.92rem;
    max-width: 440px;
    line-height: 1.5;
  }

  .lyric-line {
    width: 100%;
    text-align: left;
    display: flex;
    flex-wrap: wrap;
    gap: 0.3em;
    padding: 8px 12px;
    border-radius: 12px;
    font-size: 1.45rem;
    font-weight: 700;
    line-height: 1.35;
    color: rgba(255, 255, 255, 0.34);
    transform: scale(0.98);
    transform-origin: left center;
    transition:
      transform 0.25s cubic-bezier(0.22, 1, 0.36, 1),
      opacity 0.25s ease,
      background 0.2s ease,
      filter 0.25s ease;
  }

  .lyric-line:hover:not(.plain) {
    background: rgba(255, 255, 255, 0.06);
  }

  .lyric-line.past {
    opacity: 0.45;
    filter: blur(0.35px);
  }

  .lyric-line.active {
    transform: scale(1.03);
    opacity: 1;
    filter: none;
    background: rgba(255, 255, 255, 0.045);
  }

  .lyric-line.plain {
    font-size: 1.08rem;
    font-weight: 500;
    color: #d4d4e4;
    transform: none;
    cursor: default;
  }

  .lyric-word {
    display: inline-block;
    color: transparent;
    background-image: linear-gradient(
      90deg,
      #ffffff 0%,
      var(--lyr-c2, #5ce1ff) var(--wp, 0%),
      rgba(255, 255, 255, 0.34) var(--wp, 0%),
      rgba(255, 255, 255, 0.34) 100%
    );
    -webkit-background-clip: text;
    background-clip: text;
    transform: translateY(var(--wlift, 0px));
    text-shadow: 0 0 16px rgba(92, 225, 255, var(--wglow, 0));
  }

  .lyric-line:not(.active):not(.past) .lyric-word {
    background-image: none;
    color: rgba(255, 255, 255, 0.36);
  }

  .lyric-line.past .lyric-word {
    background-image: none;
    color: rgba(235, 240, 255, 0.65);
  }

  .lyric-interlude {
    color: rgba(255, 255, 255, 0.45);
    letter-spacing: 0.2em;
  }
</style>
