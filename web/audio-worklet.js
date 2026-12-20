// Plays the ring that the mixer's worker fills. The words, the samples and the rules for fading are
// those of src/speakers/ring.rs. Nothing here allocates, waits or sends a message while it plays.
const WRITTEN = 0, TAKEN = 1, BEATS = 2, GAPS = 3, CLOSED = 4;
const HEAD = 512;
const STEP = 1 / 128;

class Speakers extends AudioWorkletProcessor {
  constructor({ processorOptions: { buffer, words, samples, frames } }) {
    super();
    this.words = new Int32Array(buffer, words, CLOSED + 1);
    this.samples = new Float32Array(buffer, samples, frames * 2);
    this.mask = frames - 1;
    this.flowing = false;
    this.level = 0;
    // The page asks for rest before it suspends the context, so that the sound ends softly.
    this.resting = false;
    this.told = false;
    this.port.onmessage = ({ data }) => {
      this.resting = data === 'rest';
      this.told = false;
    };
  }

  process(_, [[left, right]]) {
    const { words, samples, mask, resting } = this;
    if (Atomics.load(words, CLOSED) !== 0) return false;
    Atomics.add(words, BEATS, 1);
    let taken = Atomics.load(words, TAKEN);
    let ready = (Atomics.load(words, WRITTEN) - taken) | 0;
    if (ready >= HEAD) this.flowing = true;
    for (let i = 0; i < left.length && this.flowing; i++) {
      if (resting && this.level <= 0) break;
      const next = this.level + (resting ? -STEP : STEP);
      this.level = Math.max(0, Math.min(next, ready * STEP, 1));
      const at = (taken & mask) * 2;
      left[i] = samples[at] * this.level;
      right[i] = samples[at + 1] * this.level;
      taken = (taken + 1) | 0;
      if (--ready === 0) {
        this.flowing = false;
        this.level = 0;
        Atomics.add(words, GAPS, 1);
      }
    }
    Atomics.store(words, TAKEN, taken);
    if (resting && !this.told && this.level <= 0) {
      this.told = true;
      this.port.postMessage('resting');
    }
    return true;
  }
}

registerProcessor('yoibi-speakers', Speakers);
