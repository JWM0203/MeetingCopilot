// MCR1: stream id, sequence, sample rate, first sample index. All u32 LE.
// One mono PCM16 frame every 20 ms. Audio output stays silent.
class Frames extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super()
    this.id = processorOptions.id
    this.index = this.count = 0
    this.size = sampleRate / 50
  }
  process(inputs) {
    const mono = inputs[0]?.[0]
    if (!mono) return true
    for (const v of mono) {
      if (this.index === 0) {
        this.data = new DataView(new ArrayBuffer(20 + this.size * 2))
        this.data.setUint32(0, 0x4d435231)
        this.data.setUint32(4, this.id, true)
        this.data.setUint32(8, this.count, true)
        this.data.setUint32(12, sampleRate, true)
        this.data.setUint32(16, this.size * this.count, true)
      }
      this.data.setInt16(20 + 2 * this.index++, Math.max(-32768, Math.min(32767, Math.round(v * 32768))), true)
      if (this.index === this.size) {
        this.port.postMessage(this.data.buffer, [this.data.buffer])
        this.count++
        this.index = 0
      }
    }
    return true
  }
}
registerProcessor('remote-mic', Frames)
