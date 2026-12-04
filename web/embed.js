import initWasm, { WasmGame } from "./pkg/hammer_bros.js";

const GAME_KEYS = new Set([
    "KeyW",
    "KeyA",
    "KeyS",
    "KeyD",
    "Space",
    "KeyF",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Enter",
    "ShiftRight",
    "Slash",
    "KeyB",
    "KeyP",
    "Escape",
    "KeyR",
]);

const SCROLL_KEYS = new Set([
    "Space",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
]);

function readControlsOverride() {
    if (typeof window === "undefined") {
        return null;
    }
    try {
        const param = new URLSearchParams(window.location.search).get("controls");
        if (param === "touch" || param === "mobile") {
            return "mobile";
        }
        if (param === "desktop" || param === "keyboard") {
            return "desktop";
        }
    } catch {
        // Ignore malformed query strings.
    }
    return null;
}

/**
 * Dynamically detects whether the user is on a mobile/touch primary surface.
 * Supports `?controls=touch` / `?controls=desktop` query overrides for testing.
 *
 * @param {"auto" | "mobile" | "desktop"} [surfaceMode="auto"]
 * @returns {boolean}
 */
export function detectMobileSurface(surfaceMode = "auto") {
    if (surfaceMode === "mobile") {
        return true;
    }
    if (surfaceMode === "desktop") {
        return false;
    }

    const override = readControlsOverride();
    if (override === "mobile") {
        return true;
    }
    if (override === "desktop") {
        return false;
    }

    if (typeof window === "undefined") {
        return false;
    }

    const coarsePointer =
        typeof window.matchMedia === "function" &&
        window.matchMedia("(pointer: coarse)").matches;
    const noHover =
        typeof window.matchMedia === "function" &&
        window.matchMedia("(hover: none)").matches;
    const hasTouchPoints =
        typeof navigator !== "undefined" && navigator.maxTouchPoints > 0;

    if (coarsePointer && (noHover || window.innerWidth <= 1024)) {
        return true;
    }

    return noHover && hasTouchPoints;
}

class RetroSynth {
    constructor(enabled) {
        this.enabled = Boolean(enabled);
        this.ctx = null;
    }

    setEnabled(enabled) {
        this.enabled = Boolean(enabled);
    }

    unlock() {
        if (!this.enabled || typeof window === "undefined") {
            return;
        }
        const AudioCtx = window.AudioContext || window.webkitAudioContext;
        if (!AudioCtx) {
            return;
        }
        if (!this.ctx) {
            this.ctx = new AudioCtx();
        }
        if (this.ctx.state === "suspended") {
            this.ctx.resume().catch(() => {});
        }
    }

    play(eventName) {
        if (!this.enabled) {
            return;
        }
        this.unlock();
        if (!this.ctx || this.ctx.state !== "running") {
            return;
        }

        const now = this.ctx.currentTime;
        switch (eventName) {
            case "hammer_swing":
                this._tone("triangle", 280, 120, 0.09, 0.12, now);
                break;
            case "monster_hit":
                this._tone("square", 210, 95, 0.08, 0.14, now);
                break;
            case "monster_defeat":
                this._tone("square", 320, 520, 0.08, 0.13, now);
                this._tone("triangle", 520, 740, 0.10, 0.12, now + 0.05);
                break;
            case "player_hurt":
                this._tone("sawtooth", 170, 75, 0.16, 0.16, now);
                break;
            case "player_down":
                this._tone("sawtooth", 240, 80, 0.34, 0.17, now);
                break;
            case "player_revive":
                this._tone("triangle", 392, 392, 0.09, 0.14, now);
                this._tone("triangle", 523, 523, 0.09, 0.14, now + 0.08);
                this._tone("triangle", 659, 784, 0.18, 0.15, now + 0.16);
                break;
            case "wave_start":
                this._tone("square", 262, 262, 0.09, 0.10, now);
                this._tone("square", 330, 330, 0.09, 0.10, now + 0.09);
                this._tone("square", 392, 523, 0.18, 0.12, now + 0.18);
                break;
            case "boss_charge":
                this._tone("sawtooth", 115, 62, 0.28, 0.18, now);
                break;
            case "boss_summon":
                this._tone("sawtooth", 160, 310, 0.24, 0.14, now);
                break;
            case "victory":
                this._tone("square", 392, 392, 0.10, 0.12, now);
                this._tone("square", 523, 523, 0.10, 0.12, now + 0.10);
                this._tone("square", 659, 659, 0.12, 0.12, now + 0.20);
                this._tone("triangle", 784, 1046, 0.32, 0.16, now + 0.32);
                break;
            case "game_over":
                this._tone("sawtooth", 310, 260, 0.14, 0.14, now);
                this._tone("sawtooth", 240, 180, 0.16, 0.14, now + 0.14);
                this._tone("sawtooth", 165, 85, 0.36, 0.16, now + 0.30);
                break;
            default:
                break;
        }
    }

    _tone(type, startFreq, endFreq, duration, peakGain, startTime) {
        const osc = this.ctx.createOscillator();
        const gain = this.ctx.createGain();
        osc.type = type;
        osc.frequency.setValueAtTime(startFreq, startTime);
        if (endFreq !== startFreq) {
            osc.frequency.exponentialRampToValueAtTime(
                Math.max(endFreq, 20),
                startTime + duration
            );
        }

        gain.gain.setValueAtTime(0.0001, startTime);
        gain.gain.linearRampToValueAtTime(peakGain, startTime + 0.01);
        gain.gain.exponentialRampToValueAtTime(0.0001, startTime + duration);

        osc.connect(gain);
        gain.connect(this.ctx.destination);
        osc.start(startTime);
        osc.stop(startTime + duration + 0.02);
    }

    close() {
        if (this.ctx) {
            this.ctx.close().catch(() => {});
            this.ctx = null;
        }
    }
}

function isEditableElement(target) {
    if (!target || typeof target !== "object") {
        return false;
    }
    const tag = (target.tagName || "").toUpperCase();
    return (
        tag === "INPUT" ||
        tag === "TEXTAREA" ||
        tag === "SELECT" ||
        Boolean(target.isContentEditable)
    );
}

/**
 * Mounts HammerBros onto a canvas element and returns a lifecycle controller.
 *
 * @param {object} options
 * @param {string} [options.canvasId="hammer-bros-canvas"]
 * @param {string|URL} [options.wasmUrl]
 * @param {boolean} [options.soundEnabled=true]
 * @param {boolean} [options.captureWindowKeys=true]
 * @param {"auto" | "mobile" | "desktop"} [options.surfaceMode="auto"]
 * @param {(state: object) => void} [options.onStateChange]
 */
export async function mountHammerBros({
    canvasId = "hammer-bros-canvas",
    wasmUrl,
    soundEnabled = true,
    captureWindowKeys = true,
    surfaceMode = "auto",
    onStateChange,
} = {}) {
    if (wasmUrl) {
        await initWasm({ module_or_path: wasmUrl });
    } else {
        await initWasm();
    }

    const canvas = document.getElementById(canvasId);
    if (!canvas) {
        throw new Error(`HammerBros canvas element '#${canvasId}' not found.`);
    }

    const game = new WasmGame(canvasId);
    const synth = new RetroSynth(soundEnabled);

    const hasExplicitSurfaceOverride =
        surfaceMode !== "auto" || readControlsOverride() !== null;
    let lockedTouchFromInteraction = false;

    game.set_mobile_mode(detectMobileSurface(surfaceMode));

    let destroyed = false;
    let rafId = null;
    let lastTimestamp = null;
    let lastSnapshotJson = "";

    const readState = () => ({
        phase: game.phase_name(),
        wave: game.wave(),
        totalWaves: game.total_waves(),
        teamScore: game.team_score(),
        p1Score: game.p1_score(),
        p2Score: game.p2_score(),
        monstersRemaining: game.monsters_remaining(),
        p2AiEnabled: game.is_p2_ai(),
        mobileMode: game.is_mobile_mode(),
        soundEnabled: synth.enabled,
    });

    const emitStateIfChanged = () => {
        if (typeof onStateChange !== "function" || destroyed) {
            return;
        }
        const snapshot = readState();
        const serialized = JSON.stringify(snapshot);
        if (serialized !== lastSnapshotJson) {
            lastSnapshotJson = serialized;
            onStateChange(snapshot);
        }
    };

    const flushAudio = () => {
        const events = game.drain_sound_events();
        for (let i = 0; i < events.length; i += 1) {
            synth.play(events[i]);
        }
    };

    const keyTarget = captureWindowKeys ? window : canvas;
    if (!captureWindowKeys && canvas.tabIndex < 0) {
        canvas.tabIndex = 0;
    }

    const handleCanvasPointerDown = (event) => {
        synth.unlock();
        if (!captureWindowKeys) {
            canvas.focus();
        }
        if (
            !hasExplicitSurfaceOverride &&
            event.pointerType === "touch" &&
            !game.is_mobile_mode()
        ) {
            lockedTouchFromInteraction = true;
            game.set_mobile_mode(true);
            emitStateIfChanged();
        }
    };

    const handleKeyDown = (event) => {
        if (destroyed) {
            return;
        }
        if (captureWindowKeys && isEditableElement(event.target)) {
            return;
        }
        if (!GAME_KEYS.has(event.code)) {
            return;
        }
        if (SCROLL_KEYS.has(event.code)) {
            event.preventDefault();
        }
        synth.unlock();
        game.set_key(event.code, true);
    };

    const handleKeyUp = (event) => {
        if (destroyed || !GAME_KEYS.has(event.code)) {
            return;
        }
        game.set_key(event.code, false);
    };

    const handleBlur = () => {
        if (destroyed) {
            return;
        }
        game.clear_keys();
        lastTimestamp = null;
    };

    const handleVisibilityChange = () => {
        if (document.hidden && !destroyed) {
            game.clear_keys();
            lastTimestamp = null;
        }
    };

    const mediaQueries = [];
    const handleMediaChange = () => {
        if (destroyed || hasExplicitSurfaceOverride || lockedTouchFromInteraction) {
            return;
        }
        const nextMobile = detectMobileSurface("auto");
        if (nextMobile !== game.is_mobile_mode()) {
            game.clear_keys();
            game.set_mobile_mode(nextMobile);
            emitStateIfChanged();
        }
    };

    if (!hasExplicitSurfaceOverride && typeof window.matchMedia === "function") {
        for (const query of ["(pointer: coarse)", "(hover: none)"]) {
            const mql = window.matchMedia(query);
            if (typeof mql.addEventListener === "function") {
                mql.addEventListener("change", handleMediaChange);
                mediaQueries.push(mql);
            }
        }
    }

    keyTarget.addEventListener("keydown", handleKeyDown);
    keyTarget.addEventListener("keyup", handleKeyUp);
    canvas.addEventListener("pointerdown", handleCanvasPointerDown);
    window.addEventListener("blur", handleBlur);
    document.addEventListener("visibilitychange", handleVisibilityChange);

    const tick = (timestamp) => {
        if (destroyed) {
            return;
        }
        if (lastTimestamp === null) {
            lastTimestamp = timestamp;
        }
        const dt = Math.min(Math.max((timestamp - lastTimestamp) / 1000, 0), 0.05);
        lastTimestamp = timestamp;

        game.step(dt);
        flushAudio();
        emitStateIfChanged();

        rafId = window.requestAnimationFrame(tick);
    };

    emitStateIfChanged();
    rafId = window.requestAnimationFrame(tick);

    return {
        start() {
            if (destroyed) return;
            synth.unlock();
            game.start();
            flushAudio();
            emitStateIfChanged();
        },
        restart() {
            if (destroyed) return;
            synth.unlock();
            game.restart();
            flushAudio();
            emitStateIfChanged();
        },
        togglePause() {
            if (destroyed) return;
            game.toggle_pause();
            emitStateIfChanged();
        },
        toggleBotBro() {
            if (destroyed) return;
            game.toggle_p2_ai();
            emitStateIfChanged();
        },
        setBotBro(enabled) {
            if (destroyed) return;
            game.set_p2_ai(Boolean(enabled));
            emitStateIfChanged();
        },
        setMobileMode(enabled) {
            if (destroyed) return;
            game.set_mobile_mode(Boolean(enabled));
            emitStateIfChanged();
        },
        isMobileMode() {
            return destroyed ? false : game.is_mobile_mode();
        },
        setVirtualStick(x, y) {
            if (destroyed) return;
            game.set_virtual_stick(x, y);
        },
        setVirtualSwing(pressed) {
            if (destroyed) return;
            if (pressed) {
                synth.unlock();
            }
            game.set_virtual_swing(Boolean(pressed));
        },
        setSoundEnabled(enabled) {
            if (destroyed) return;
            synth.setEnabled(enabled);
            if (enabled) {
                synth.unlock();
            }
            emitStateIfChanged();
        },
        isSoundEnabled() {
            return synth.enabled;
        },
        getState() {
            return destroyed ? null : readState();
        },
        destroy() {
            if (destroyed) {
                return;
            }
            destroyed = true;
            if (rafId !== null) {
                window.cancelAnimationFrame(rafId);
                rafId = null;
            }
            for (const mql of mediaQueries) {
                mql.removeEventListener("change", handleMediaChange);
            }
            keyTarget.removeEventListener("keydown", handleKeyDown);
            keyTarget.removeEventListener("keyup", handleKeyUp);
            canvas.removeEventListener("pointerdown", handleCanvasPointerDown);
            window.removeEventListener("blur", handleBlur);
            document.removeEventListener("visibilitychange", handleVisibilityChange);
            synth.close();
            game.free();
        },
    };
}
