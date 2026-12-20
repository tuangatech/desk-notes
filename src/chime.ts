// The sounds of a Focus: the chime for a done task (functional spec 14.4) and the ring of a
// reminder (14.9). They are computed here rather than shipped as files, and need no DOM until
// they are played.

export type Note = {
  /** Its pitch. */
  hz: number;
  /** When it is struck, in seconds from the start. */
  at: number;
  /** How long it rings: the time, in seconds, to fade to about a third. */
  ring: number;
  /** How loud, against the other notes; 1 when left out. */
  level?: number;
};

/** The overtones of a sound: [times the pitch, loudness, share of the ring]. */
type Overtones = number[][];

/** Two rising notes, G5 then C6, short and dry: the second rings a little longer. */
export const CHIME: Note[] = [
  { hz: 783.99, at: 0, ring: 0.12 },
  { hz: 1046.5, at: 0.14, ring: 0.24 },
];

/** A wooden bar's overtones, as on a marimba. */
const OVERTONES: Overtones = [
  [1, 1, 1],
  [4, 0.22, 0.14],
  [9.2, 0.05, 0.06],
];

/**
 * The ring of a reminder: a friendly "ding, dong, ding" on a music box. C major going up, E, G
 * and C, said twice, the second time softer: a kind nudge, not an alarm. The notes are rounder
 * and ring longer than the chime's, and the gap between the two turns lets a person who looks
 * up late still catch the second.
 */
export const REMINDER: Note[] = [
  { hz: 659.26, at: 0, ring: 0.3 },
  { hz: 783.99, at: 0.22, ring: 0.3 },
  { hz: 1046.5, at: 0.44, ring: 0.55 },
  { hz: 659.26, at: 1.7, ring: 0.3, level: 0.6 },
  { hz: 783.99, at: 1.92, ring: 0.3, level: 0.6 },
  { hz: 1046.5, at: 2.14, ring: 0.6, level: 0.6 },
];

/** A music box's bar: gentle overtones, no sharp edge. */
const MUSIC_BOX: Overtones = [
  [1, 1, 1],
  [2, 0.3, 0.45],
  [3.01, 0.1, 0.25],
  [5.4, 0.03, 0.08],
];

/** Quiet enough to be pleasant over other sounds. */
const PEAK = 0.45;
const ATTACK = 0.008;
const FADE = 0.05;

/** Samples from -1 to 1 at `rate` samples a second. */
function render(rate: number, notes: Note[], overtones: Overtones): Float32Array<ArrayBuffer> {
  const seconds = Math.max(...notes.map((note) => note.at + note.ring * 3.5));
  const samples = new Float32Array(Math.ceil(seconds * rate));
  for (const note of notes) {
    const first = Math.round(note.at * rate);
    for (let i = first; i < samples.length; i++) {
      const t = (i - first) / rate;
      const attack = Math.min(1, t / ATTACK);
      for (const [times, level, share] of overtones) {
        const fade = Math.exp(-t / (note.ring * share));
        samples[i] +=
          attack * (note.level ?? 1) * level * fade * Math.sin(2 * Math.PI * note.hz * times * t);
      }
    }
  }
  // Down to silence, so that the end does not click.
  const fading = Math.round(FADE * rate);
  let loudest = 0;
  for (let i = 0; i < samples.length; i++) {
    samples[i] *= Math.min(1, (samples.length - 1 - i) / fading);
    loudest = Math.max(loudest, Math.abs(samples[i]));
  }
  for (let i = 0; i < samples.length; i++) samples[i] *= PEAK / loudest;
  return samples;
}

/** The chime for a done task. */
export function chimeSamples(rate: number, notes: Note[] = CHIME): Float32Array<ArrayBuffer> {
  return render(rate, notes, OVERTONES);
}

/** The ring of a reminder. */
export function reminderSamples(rate: number): Float32Array<ArrayBuffer> {
  return render(rate, REMINDER, MUSIC_BOX);
}

let context: AudioContext | undefined;
/** Sounds now playing: the sound device is let go after the last one. */
let sounding = 0;

/**
 * Call from a click or a key that may lead to a sound: a web view can refuse sound that no
 * click asked for, and a clock or a reminder comes long after the click that started it.
 */
export function readyChime(): void {
  try {
    if (context) return;
    context = new AudioContext();
    // An idle sound device would keep the computer from sleeping.
    void context.suspend();
  } catch {
    // No sound is better than a task that cannot be ticked.
  }
}

/** Seconds from the start of a ring to the chime that follows it: the last "ding" has faded. */
export const DONE_AFTER = 3;

function play(samplesAt: (rate: number) => Float32Array<ArrayBuffer>, after = 0): void {
  try {
    const audio = (context ??= new AudioContext());
    const samples = samplesAt(audio.sampleRate);
    const buffer = audio.createBuffer(1, samples.length, audio.sampleRate);
    buffer.copyToChannel(samples, 0);
    const source = audio.createBufferSource();
    source.buffer = buffer;
    source.connect(audio.destination);
    source.onended = () => {
      sounding -= 1;
      if (sounding === 0) void audio.suspend();
    };
    sounding += 1;
    void audio.resume();
    // A suspended device's time stands still, so the wait is counted from when it plays.
    source.start(audio.currentTime + after);
  } catch {
    // As above.
  }
}

/** A task is done. */
export function chime(): void {
  play((rate) => chimeSamples(rate));
}

/**
 * A reminder is due. `once`: one that rings only once is done with that, and the chime of a
 * done task follows the ring.
 */
export function ring(once: boolean): void {
  play(reminderSamples);
  if (once) play((rate) => chimeSamples(rate), DONE_AFTER);
}
