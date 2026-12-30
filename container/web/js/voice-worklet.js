// Runs next to the microphone and hands over 40 milliseconds at a time.
const SAMPLES = 640;

class Microphone extends AudioWorkletProcessor {
  #part = new Float32Array(SAMPLES);
  #filled = 0;
  process([[channel]]) {
    for (const sample of channel ?? []) {
      this.#part[this.#filled++] = sample;
      if (this.#filled < SAMPLES) continue;
      this.port.postMessage(this.#part.slice());
      this.#filled = 0;
    }
    return true;
  }
}
registerProcessor("microphone", Microphone);
