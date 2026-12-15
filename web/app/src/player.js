// Plays a meeting's recording in the page: its segments one after another, each with two tracks
// (what you heard, your microphone) kept in step. One recording plays at a time in the window.
import { useLayoutEffect, useReducer } from "preact/hooks";

let current = null;
const players = new Map();

// The browser preview sets window.noforgettiMuteAudio, so trying the player never makes a sound.
const newAudio = () => Object.assign(new Audio(), { muted: !!window.noforgettiMuteAudio });

export class MeetingPlayer {
  constructor(audio, estimate) {
    this.segments = [...audio].sort((a, b) => a.segment - b.segment).map((s) => ({ tracks: s.tracks, duration: null }));
    this.estimate = estimate || 0;
    this.index = 0;
    this.offset = 0; // position in the segment before its audio is loaded
    this.elements = [];
    this.playing = false;
    this.failed = false;
    this.listeners = new Set();
    this.frame = 0;
  }

  get available() {
    return this.segments.length > 0;
  }

  subscribe(fn) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  emit() {
    this.listeners.forEach((fn) => fn());
  }

  // Unknown segment lengths are an equal share of the meeting until their metadata loads.
  length(i) {
    return this.segments[i].duration ?? this.estimate / this.segments.length;
  }

  startOf(i) {
    let sum = 0;
    for (let k = 0; k < i; k++) sum += this.length(k);
    return sum;
  }

  get duration() {
    return this.startOf(this.segments.length);
  }

  /** The longest track leads; the others follow it. */
  get lead() {
    return this.elements.reduce((best, a) => ((a.duration || 0) > (best?.duration || 0) ? a : best), this.elements[0]);
  }

  get position() {
    const inSegment = this.lead && this.lead.readyState > 0 ? this.lead.currentTime : this.offset;
    return this.startOf(this.index) + inSegment;
  }

  /** Learns every segment's length, so the bar and the times are right from the first click. */
  probe() {
    this.segments.forEach((segment) => {
      if (segment.duration != null || segment.probing) return;
      segment.probing = true;
      for (const url of segment.tracks) {
        const a = newAudio();
        a.preload = "metadata";
        a.addEventListener("loadedmetadata", () => {
          if (Number.isFinite(a.duration)) segment.duration = Math.max(segment.duration ?? 0, a.duration);
          a.removeAttribute("src");
          this.emit();
        }, { once: true });
        a.src = url;
      }
    });
  }

  load(i, offset) {
    this.unload();
    this.index = i;
    this.offset = offset;
    this.elements = this.segments[i].tracks.map((url) => {
      const a = newAudio();
      a.preload = "auto";
      a.addEventListener("loadedmetadata", () => {
        if (Number.isFinite(a.duration)) this.segments[i].duration = Math.max(this.segments[i].duration ?? 0, a.duration);
        a.currentTime = Math.min(this.offset, a.duration || this.offset);
        this.emit();
      });
      a.addEventListener("ended", () => {
        if (this.elements.every((e) => e.ended || e.error)) this.next();
      });
      a.addEventListener("error", () => this.fail());
      a.src = url;
      return a;
    });
  }

  unload() {
    for (const a of this.elements) {
      a.pause();
      a.removeAttribute("src");
      a.load();
    }
    this.elements = [];
  }

  async play() {
    if (!this.available) return;
    if (current && current !== this) current.pause();
    current = this;
    if (window.noforgettiMuteAudio) window.noforgettiPlaying = this; // preview: check sync via currentTime
    this.failed = false;
    this.probe();
    if (this.elements.length === 0) this.load(this.index, this.offset);
    this.playing = true;
    this.emit();
    try {
      await Promise.all(this.elements.map((a) => (a.ended ? null : a.play())));
    } catch (e) {
      if (e?.name !== "AbortError") this.fail();
      return;
    }
    this.tick();
  }

  pause() {
    this.playing = false;
    for (const a of this.elements) a.pause();
    if (this.lead) this.offset = this.lead.currentTime;
    cancelAnimationFrame(this.frame);
    this.emit();
  }

  toggle() {
    return this.playing ? this.pause() : this.play();
  }

  /** Jumps to a position of the whole meeting, in seconds. */
  seek(seconds) {
    let i = 0;
    while (i < this.segments.length - 1 && seconds >= this.startOf(i + 1)) i++;
    this.seekTo(i, seconds - this.startOf(i));
  }

  /** Jumps to a time within one segment (the times in a transcript count per segment). */
  seekTo(segment, seconds) {
    if (!this.available) return;
    const i = Math.min(Math.max(segment, 0), this.segments.length - 1);
    const at = Math.max(0, seconds);
    if (i !== this.index || this.elements.length === 0) {
      this.load(i, at);
      if (this.playing) this.play();
    } else {
      this.offset = at;
      for (const a of this.elements) if (a.readyState > 0) a.currentTime = Math.min(at, a.duration || at);
    }
    this.emit();
  }

  next() {
    if (this.index + 1 < this.segments.length) {
      this.load(this.index + 1, 0);
      if (this.playing) this.play();
      return;
    }
    // The end: back to the start, like a voice memo.
    this.playing = false;
    this.unload();
    this.index = 0;
    this.offset = 0;
    cancelAnimationFrame(this.frame);
    this.emit();
  }

  fail() {
    this.failed = true;
    this.pause();
  }

  /** While playing: redraw the bar and keep the second track within 0.15 s of the first. */
  tick() {
    cancelAnimationFrame(this.frame);
    let frames = 0;
    const step = () => {
      if (!this.playing) return;
      if (++frames % 20 === 0) {
        const lead = this.lead;
        for (const a of this.elements) {
          if (a === lead || a.ended || lead.currentTime >= (a.duration || 0)) continue;
          if (Math.abs(a.currentTime - lead.currentTime) > 0.15) a.currentTime = lead.currentTime;
        }
      }
      this.emit();
      this.frame = requestAnimationFrame(step);
    };
    this.frame = requestAnimationFrame(step);
  }

  destroy() {
    this.pause();
    this.unload();
    if (current === this) current = null;
  }
}

/** The player of a history item, the same one in the list and in the note, so playback carries over. */
export function playerFor(item) {
  const key = item.id + "|" + JSON.stringify(item.audio ?? []);
  let player = players.get(key);
  if (!player) {
    for (const [k, p] of players) if (k.startsWith(item.id + "|")) (p.destroy(), players.delete(k));
    player = new MeetingPlayer(item.audio ?? [], item.durationSeconds);
    players.set(key, player);
  }
  return player;
}

export function forgetPlayer(id) {
  for (const [k, p] of players) if (k.startsWith(id + "|")) (p.destroy(), players.delete(k));
}

/** Re-renders while the player changes. */
export function usePlayer(player) {
  const [, tick] = useReducer((n) => n + 1, 0);
  useLayoutEffect(() => player?.subscribe(tick), [player]);
  return player;
}
