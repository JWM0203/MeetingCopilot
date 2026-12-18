'use strict'

// A fresh P-256 key per connection. The ordered public keys bind the two
// traffic keys, a human comparison code and the tab's reconnect proofs.
function sealedSocket(url, onFailure) {
  const subtle = crypto.subtle
  if (!subtle || !url.startsWith('wss://')) throw Error('Invalid secure connection')
  const encoder = new TextEncoder()
  const decoder = new TextDecoder('utf-8', {fatal:true})
  const label = name => encoder.encode('MeetingCopilot/v2/' + name)
  let binding, tx, rx, code, expectedProof
  async function handshake(data) {
    const server = new Uint8Array(data)
    if (server.length !== 65 || server[0] !== 4) throw Error('Invalid public key')
    const alg = {name:'ECDH', namedCurve:'P-256'}
    const peer = await subtle.importKey('raw', server, alg, false, [])
    const pair = await subtle.generateKey(alg, false, ['deriveBits'])
    const client = await subtle.exportKey('raw', pair.publicKey)
    binding = new Uint8Array(await subtle.digest('SHA-256', new Uint8Array([...server, ...new Uint8Array(client)])))
    const secret = await subtle.deriveBits({name:'ECDH', public:peer}, pair.privateKey, 256)
    const root = await subtle.importKey('raw', secret, 'HKDF', false, ['deriveKey','deriveBits'])
    const params = name => ({name:'HKDF', hash:'SHA-256', salt:binding, info:label(name)})
    const aes = {name:'AES-GCM', length:256}
    tx = await subtle.deriveKey(params('client'), root, aes, false, ['encrypt'])
    rx = await subtle.deriveKey(params('server'), root, aes, false, ['decrypt'])
    const digits = await subtle.deriveBits(params('code'), root, 64)
    if (closed || raw.readyState !== WebSocket.OPEN) return
    raw.send(client)
    code = String(new DataView(digits).getBigUint64(0) % 1000000n).padStart(6,'0')
    socket.onopen?.()
  }

  async function prepareHello(clear) {
    if (clear[0] !== 1) throw Error('Expected hello')
    const {invite,resume} = JSON.parse(decoder.decode(clear.subarray(1)))
    const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/
    if (!uuid.test(resume) || (invite !== null && !uuid.test(invite))) throw Error('Invalid hello')
    const bytes = Uint8Array.from(resume.replaceAll('-', '').match(/../g), x => parseInt(x,16))
    const key = await subtle.importKey('raw', bytes, {name:'HMAC',hash:'SHA-256'}, false, ['sign'])
    async function proof(side) {
      const message = new Uint8Array([...label(side + '-proof'), ...binding])
      const mac = new Uint8Array(await subtle.sign('HMAC', key, message),0,16)
      mac[6] = (mac[6] & 15) | 64
      mac[8] = (mac[8] & 63) | 128
      const hex = Array.from(mac, x => x.toString(16).padStart(2,'0')).join('')
      return [hex.slice(0,8),hex.slice(8,12),hex.slice(12,16),hex.slice(16,20),hex.slice(20)].join('-')
    }
    expectedProof = await proof('server')
    if (invite !== null) return clear
    const hello = JSON.stringify({invite:null,resume:await proof('client')})
    return new Uint8Array([1,...encoder.encode(hello)])
  }

  // Same implicit sequence as seal.rs. The unique salt and direction select
  // the key, and each authenticated frame consumes exactly one counter value.
  function params(seq) {
    if (seq > 0xffffffff) throw Error('Sequence exhausted')
    const iv = new Uint8Array(12)
    new DataView(iv.buffer).setUint32(8, seq)
    return {name:'AES-GCM', iv, tagLength:128}
  }

  const raw = new WebSocket(url)
  raw.binaryType = 'arraybuffer'
  let closed = false, sent = 0, received = 0
  let sending = Promise.resolve(), receiving = Promise.resolve()
  let pending = 0, inbound = 0, messages = 0
  function fail() {
    if (closed) return
    socket.close()
    onFailure()
  }

  const socket = {
    get code() { return code },
    get readyState() {
      if (closed) return WebSocket.CLOSED
      return !code && raw.readyState === WebSocket.OPEN ? WebSocket.CONNECTING : raw.readyState
    },
    // Include work waiting on WebCrypto in the microphone backpressure check.
    get bufferedAmount() { return pending + raw.bufferedAmount },
    close() {
      if (closed) return
      closed = true
      raw.close()
    },
    send(data) {
      if (socket.readyState !== WebSocket.OPEN) return
      const text = typeof data === 'string'
      if (!text && !(data instanceof ArrayBuffer)) return fail()
      const body = text ? encoder.encode(data) : new Uint8Array(data)
      if (body.byteLength > 3860 || socket.bufferedAmount > 65536) return fail()
      const clear = new Uint8Array(body.byteLength + 1)
      clear[0] = text ? 1 : 2
      clear.set(body, 1)
      const size = clear.byteLength + 16
      pending += size
      sending = sending.then(async () => {
        if (closed) return
        const payload = sent ? clear : await prepareHello(clear)
        const frame = await subtle.encrypt(params(++sent), tx, payload)
        if (closed || raw.readyState !== WebSocket.OPEN) return
        raw.send(frame)
      }).catch(fail).finally(() => { pending -= size })
    }
  }

  raw.onmessage = ({data}) => {
    if (closed) return
    if (!(data instanceof ArrayBuffer) || data.byteLength < 17 || data.byteLength > 2 * 1024 * 1024 ||
        messages >= 32 || inbound + data.byteLength > 4 * 1024 * 1024) return fail()
    messages++
    inbound += data.byteLength
    receiving = receiving.then(async () => {
      if (closed) return
      if (!code) return handshake(data)
      const clear = new Uint8Array(await subtle.decrypt(params(++received), rx, data))
      if (clear[0] !== 1) throw Error('Unexpected message')
      const body = JSON.parse(decoder.decode(clear.subarray(1)))
      if (body.type === 'pending' || body.type === 'state') {
        if (!expectedProof || body.proof !== expectedProof) throw Error('Invalid session proof')
        delete body.proof
      }
      if (!closed) socket.onmessage?.({data:JSON.stringify(body)})
    }).catch(fail).finally(() => {
      messages--
      inbound -= data.byteLength
    })
  }
  // A final revocation can arrive immediately before a transport close.
  raw.onclose = () => receiving.then(() => {
    if (closed) return
    closed = true
    socket.onclose?.()
  })
  return socket
}
