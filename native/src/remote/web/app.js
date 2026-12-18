'use strict'
// Only the tab which paired retains a reconnect capability. Closing it forgets the credential.
const relay = location.hostname.endsWith('.tunnl.gg')
let invite = relay ? /^\/pair\/([a-f0-9-]{36})$/.exec(location.pathname)?.[1] : location.hash.slice(1)
history.replaceState(null, '', '/')
const $ = selector => document.querySelector(selector)
const control = id => $('[data-act="'+id+'"]')
const icon = id => '<svg aria-hidden="true"><use href="#'+id+'"/></svg>'
const dialog = $('dialog')
const resume = crypto.randomUUID()
const providers = {bailian:'阿里云百炼',cloud:'云端识别服务',local:'电脑上的本地模型'}
const warnings = {
  busy:'请先在电脑上暂停其他音源，等上一段转写完成。',
  asr:'识别服务未就绪，请在电脑上检查音频设置。',
  interrupted:'网页收音已中断。需要继续时请手动开麦。',
  gap:'音频传输不连续，收音已停止。请检查网络后重新开启。',
  stale:'这条发言已过期，请重新选择。',
  answerBusy:'请等待当前回答完成后再提问。',
  model:'请在电脑上配置回答模型。'
}
let socket, session, state, selection, recording, noticeTimer, retry, deadline, lastSeen
let version = 0, attempts = 0, joined = false, finished = false, follow = true
let linesKey = '', showTranslation = true, answering = false, confirmAction

function notify(text) {
  clearTimeout(noticeTimer)
  $('.toast').textContent = text
  $('.toast').hidden = false
  noticeTimer = setTimeout(()=>$('.toast').hidden = true, 2700)
}
function modal(title, text, code='', action=null, label='') {
  $('#heading').textContent = title
  $('#detail').textContent = text
  $('#code').textContent = code
  $('#confirm').hidden = !action
  $('#confirm').textContent = label
  $('#dismiss').textContent = action ? '取消' : finished ? '关闭' : '断开'
  confirmAction = action
  if (!dialog.open) dialog.showModal()
}
function send(type, fields={}) {
  if (socket?.readyState !== WebSocket.OPEN) return false
  socket.send(JSON.stringify({type, ...fields}))
  return true
}
function tab(name) {
  $('.screen').dataset.tab = name
  for (const k of ['talk','reply']) control(k).setAttribute('aria-pressed', String(name===k))
  renderActions()
}
function renderActions() {
  const m = control('mic'), a = control('ask')
  const active = state?.turn?.state === 'streaming'
  const back = $('.device').clientWidth < 760 && $('.screen').dataset.tab === 'reply'
  const cancel = active && state.turn.cancel
  const supported = window.isSecureContext && navigator.mediaDevices?.getUserMedia && window.AudioWorkletNode
  m.disabled = !recording && (!state?.mic || state.busy || !supported)
  m.title = !supported ? '当前浏览器不支持安全收音，请使用支持麦克风的浏览器。' : ''
  m.classList.toggle('busy', !!recording)
  m.innerHTML = recording ? icon('stop')+'停止收音' : icon('mic')+'网页麦克风'
  a.disabled = !cancel && !back && (!state?.ask || !selection || active || answering)
  a.classList.toggle('busy', !!cancel)
  a.innerHTML = cancel ? icon('stop')+'停止生成' : back ? icon('caption')+'返回转写' : icon('spark')+'回答选中句'
  control('copy').hidden = !state?.turn?.body
}
function renderLines() {
  const key = JSON.stringify([state.lines,selection,showTranslation,!!state.partial.length])
  const box = $('.thread')
  const partial = state.partial.join(' ')
  const changed = key !== linesKey || $('#partial').textContent !== partial
  const nearEnd = box.scrollHeight - box.scrollTop - box.clientHeight < 48
  if (key !== linesKey) {
    linesKey = key
    const previous = box.scrollTop
    const content = document.createDocumentFragment()
    for (const item of state.lines) {
      const button = document.createElement('button')
      button.className = item.me ? 'line mine' : 'line'
      button.dataset.id = item.id
      button.setAttribute('aria-pressed', String(item.id===selection))
      button.innerHTML = '<span class="by"><b></b><time></time>'+icon('check')+'</span><span class="zh"></span><span class="trans"></span>'
      button.querySelector('b').textContent = item.me ? '我' : '对方'
      button.querySelector('time').textContent = new Date(item.ts).toLocaleTimeString('zh-CN',{hour:'2-digit',minute:'2-digit',hour12:false})
      button.querySelector('.zh').textContent = item.text
      const trans = button.querySelector('.trans')
      trans.textContent = item.translation || (item.translating ? '翻译中…' : '')
      trans.hidden = !showTranslation || !trans.textContent
      content.append(button)
    }
    if (!state.lines.length && !state.partial.length) content.append('等待第一句发言…')
    $('#lines').replaceChildren(content)
    if (!follow) box.scrollTop = previous
  }
  $('#partial').textContent = partial
  if (changed && follow && nearEnd) box.scrollTop = box.scrollHeight
}
function render() {
  renderActions()
  const turn = state.turn
  if (!state.lines.some(l => l.id===selection)) follow=true
  if (follow) selection=state.lines.at(-1)?.id
  renderLines()
  $('.quote').textContent = turn?.q || ''
  $('.quote').hidden = !turn
  $('h2').textContent = turn ? turn.lead : '回答建议'
  $('h2').hidden = !!turn && !turn.lead
  $('.body').textContent = turn ? (turn.rest || (!turn.body && turn.state==='streaming'?'正在生成…':'')) : '选中一句发言，即可在电脑和网页同步查看回答。'
  $('.body').classList.toggle('running',turn?.state==='streaming')
  $('.badge').textContent = state.silent ? '未检测到声音' : state.receiving ? '收音中' : state.stream || recording ? '正在准备' : '已连接'
  $('.scope').textContent = providers[state.provider]
  $('.info').textContent = warnings[state.problem] || (turn?.state==='error' ? '回答已停止或生成失败，请在电脑上查看。' :
    state.mic && control('mic').title ? control('mic').title :
    recording && !state.receiving ? '正在准备麦克风，显示「收音中」后请说话。' :
    !state.mic && !state.ask ? '当前只读 · 可在电脑上分别授权提问和麦克风' :
    state.silent ? '请检查输入设备，或靠近麦克风说话。' :
    state.receiving ? '网页麦克风 · '+providers[state.provider] : '')
  $('.info').hidden = !$('.info').textContent
  $('progress').hidden = !state.receiving
  $('progress').value = state.level
  control('lang').setAttribute('aria-pressed', String(showTranslation && state.translations))
  control('lang').title = !state.translations ? '请在电脑上开启自动翻译' : showTranslation ? '隐藏译文' : '显示译文'
  control('lang').setAttribute('aria-label',control('lang').title)
}
function clearScreen() {
  state=null
  linesKey=''
  answering=false
  for (const node of document.querySelectorAll('#lines,#partial,.quote,h2,.body,.info,.scope,.toast')) node.replaceChildren()
  $('.badge').textContent='未连接'
  $('progress').hidden=true
  renderActions()
}
function stopMic(signal=true) {
  const old=recording
  if (!old) return
  recording=null
  clearTimeout(old.timer)
  old.device?.getTracks().forEach(t=>t.stop())
  old.node?.disconnect()
  old.source?.disconnect()
  old.ctx?.close().catch(()=>{})
  if (signal && old.requested) send('stop',{stream:old.id})
  if(state)render()
}
async function startMic() {
  if (recording || !state?.mic || state.busy || document.hidden) return
  const current=recording={id:crypto.getRandomValues(new Uint32Array(1))[0]||1,active:false}
  render()
  try {
    const ctx=current.ctx=new AudioContext(relay ? {sampleRate:16000} : {})
    if (!ctx.audioWorklet || ![16000,24000,32000,44100,48000,96000].includes(ctx.sampleRate)) throw Error()
    await ctx.resume()
    if (recording!==current)return
    const moduleUrl=relay ? URL.createObjectURL(new Blob([$('#audio-module').textContent],{type:'text/javascript'})) : '/frames.js'
    try { await ctx.audioWorklet.addModule(moduleUrl) }
    finally { if (relay) URL.revokeObjectURL(moduleUrl) }
    if (recording!==current)return
    const input=await navigator.mediaDevices.getUserMedia({audio:{channelCount:1,echoCancellation:true,noiseSuppression:true,autoGainControl:true}})
    if (recording!==current){input.getTracks().forEach(t=>t.stop());return}
    current.device=input
    const lost=()=>{if(recording===current){stopMic();notify('收音已中断')}}
    input.getAudioTracks()[0].onended=lost
    const node=current.node=new AudioWorkletNode(ctx,'remote-mic',{channelCount:1,channelCountMode:'explicit',processorOptions:{id:current.id}})
    current.source=ctx.createMediaStreamSource(input)
    node.onprocessorerror=lost
    node.port.onmessage=e=>{
      if (recording!==current || !current.active)return
      if(socket.readyState!==1 || socket.bufferedAmount>32768){lost();return}
      socket.send(e.data)
    }
    current.requested=send('start',{stream:current.id})
    if (!current.requested) { lost(); return }
    current.timer=setTimeout(lost,5000)
  } catch(e) {
    if(recording!==current)return
    stopMic()
    // Some browsers use NotSupportedError even for an explicitly blocked device.
    let denied = e.name === 'NotAllowedError'
    if (!denied && navigator.permissions) {
      try { denied = (await navigator.permissions.query({name:'microphone'})).state === 'denied' }
      catch { /* Permission queries are optional on mobile browsers. */ }
    }
    if (state && !recording) notify(denied ? '麦克风未授权，可在浏览器的网站权限中允许后重试。' : '无法打开麦克风，请检查设备和浏览器权限')
  }
}
function message(data) {
  lastSeen=Date.now()
  if (data.type==='pong')return
  if(data.type==='revoked'){leave(false);return}
  if(data.seq<=version)return
  version=data.seq
  joined=true
  invite=null
  attempts=0
  deadline=0
  if(data.type==='pending'){
    modal('在电脑上确认配对','请核对两端数字，一致后在电脑上确认。',relay?socket.code:data.code)
    return
  }
  if(data.type!=='state'||(session && session!==data.sid)){leave(false);return}
  session=data.sid
  if(!state){dialog.close();confirmAction=null}
  if(answering && (!data.ask || data.turn?.id!==state?.turn?.id || data.problem)){
    answering=false
    if(data.turn?.id!==state?.turn?.id){tab('reply');$('article').scrollTop=0}
  }
  state=data
  const rec=recording
  if(rec){
    if(!state.mic || (rec.active && state.stream!==rec.id) || (rec.requested && !state.stream && state.problem)){
      stopMic(false)
    } else if(!rec.active && state.stream===rec.id){
      clearTimeout(rec.timer)
      rec.active=true
      rec.source.connect(rec.node).connect(rec.ctx.destination)
    }
  }
  render()
}
function leave(signal=true) {
  finished=true
  invite=null
  clearTimeout(retry)
  stopMic(signal)
  const closing=socket
  // Let the host read Leave before closing the transport. Hide the content
  // immediately, even if the connection stalls before the close frame.
  if (signal && send('leave')) setTimeout(()=>closing.close(),1200)
  else closing?.close()
  clearScreen()
  modal('连接已结束','如需重新连接，请在电脑上重新配对。')
}
function connect() {
  if (finished)return
  if(!joined && !invite){leave(false);return}
  let ws
  try {
    const url='wss://'+location.host+'/link'
    if(location.protocol!=='https:') throw Error()
    ws=socket=relay ? sealedSocket(url,()=>{if(ws===socket&&!finished)leave(false)}) : new WebSocket(url)
  } catch { leave(false);return }
  lastSeen=Date.now()
  ws.onopen=()=>{if(ws===socket && !finished)ws.send(JSON.stringify({invite,resume}))}
  ws.onmessage=e=>{if(!finished&&ws===socket)message(JSON.parse(e.data))}
  ws.onclose=()=>disconnected(ws)
}
function disconnected(ws) {
    if(finished||ws!==socket)return
    socket=null
    ws.close()
    stopMic(false)
    clearScreen()
    if(!deadline)deadline=Date.now()+85000
    if(!joined||Date.now()>=deadline){leave(false);return}
    modal('连接中断 · 正在重连','麦克风已停止。恢复连接后需手动重新开启。')
    retry=setTimeout(connect,Math.min(5000,350*2**attempts++))
}
setInterval(()=>{
  if(finished || !socket)return
  if(Date.now()-lastSeen>(relay?15000:8500))disconnected(socket)
  else send('ping')
},2200)
$('#confirm').onclick=()=>{
  const fn=confirmAction
  confirmAction=null
  dialog.close()
  fn?.()
}
function dismiss(){
  if(confirmAction||finished){confirmAction=null;dialog.close()}
  else leave()
}
$('#dismiss').onclick=dismiss
dialog.oncancel=e=>{e.preventDefault();dismiss()}
document.addEventListener('click',async e=>{
  const btn=e.target.closest('button')
  if(!btn||!state)return
  if(btn.dataset.id){
    selection=Number(btn.dataset.id)
    follow=selection===state.lines.at(-1)?.id
    render();return
  }
  const action=btn.dataset.act
  if(action==='talk'||action==='reply'){tab(action);if(action==='talk')renderLines()}
  if(action==='lang'){
    if(!state.translations){notify('请在电脑上开启自动翻译');return}
    showTranslation=!showTranslation
    render()
  }
  if(action==='ask'){
    if(state.turn?.cancel)send('cancel',{turn:state.turn.id})
    else if($('.device').clientWidth<760 && $('.screen').dataset.tab==='reply'){tab('talk');renderLines()}
    else if(!answering && state.ask && selection){
      answering=send('ask',{request:crypto.randomUUID(),segment:selection})
      renderActions()
    }
  }
  if(action==='copy'){
    try {await navigator.clipboard.writeText(state.turn.body);notify('已复制')}
    catch{notify('请手动复制')}
  }
  if(action==='leave')leave()
  if(action==='mic'){
    if(recording)stopMic()
    else if(!navigator.mediaDevices?.getUserMedia || !window.isSecureContext)notify('需要安全连接和麦克风权限')
    else modal('使用网页麦克风',(relay?'声音经加密中继传到电脑，再送往':'当前设备的声音将通过电脑送往')+providers[state.provider]+'。翻译与回答使用电脑配置的模型，云端调用可能计费。切到后台即停。','',startMic,'开始收音')
  }
})
window.addEventListener('resize',renderActions)
document.addEventListener('visibilitychange',()=>{if(document.hidden)stopMic()})
window.addEventListener('pagehide',()=>leave())
clearScreen()
modal('正在连接','请保持当前页面打开。')
connect()
