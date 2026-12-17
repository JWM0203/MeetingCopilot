// Disposable local WebRTC test peers, no signalling server, audio or external ICE service.
const peer = new RTCPeerConnection({iceServers: []});
const video = document.createElement('video');
video.muted = true;
video.playsInline = true;
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
const fixture = document.createElement('canvas');
const ctx = fixture.getContext('2d', {willReadFrequently: true});
let source, fail, mode, recorder, blobs = [], armed = false, lost = 0;
let samples = 0;
async function description(sdp) {
    if(sdp) await peer.setRemoteDescription(sdp);
    await peer.setLocalDescription(sdp ? await peer.createAnswer() : await peer.createOffer());
    for(let i=0; i<60 && peer.iceGatheringState!=='complete'; i++) await delay(50);
    return peer.localDescription.toJSON();
}
peer.ontrack = async e => {
    video.srcObject = new MediaStream([e.track]);
    await video.play();
};
function near(rgb) {
    return Math.abs(rgb[0]-25)<24 && Math.abs(rgb[1]-150)<24 && Math.abs(rgb[2]-197)<24;
}
function guarded(markers) {
    if (![[9,9], [9,fixture.height-10],[fixture.width-10,9],[fixture.width-10,fixture.height-10]]
        .every(([x,y])=>near(ctx.getImageData(x,y,1,1).data))) return false;
    // Send only the synthetic crop, and only while its stage marker exists.
    const row = ctx.getImageData(0,30,fixture.width,1).data;
    return markers.some(x=>row[4*x]>200 && row[4*x+1]>200 && row[4*x+2]>200);
}
async function share({x,y,w,h,screenW,screenH,windowOnly,markers}) {
    try {
        source=await navigator.mediaDevices.getDisplayMedia({video:{
            displaySurface: windowOnly?'window':'monitor',cursor:'never',
            width:{ideal:screenW},height:{ideal:screenH},frameRate:{ideal:15,max:15}
        }, audio:false});
        const track=source.getVideoTracks()[0];
        const settings=track.getSettings();
        mode=settings.displaySurface;
        if(mode!==(windowOnly?'window':'monitor') || source.getAudioTracks().length)
            throw Error('Wrong capture surface');
        video.srcObject=source;
        await video.play();
        fixture.width=w;
        fixture.height=h;
        const crop=document.createElement('canvas');
        crop.width=w;
        crop.height=h;
        const out=crop.getContext('2d');
        function pump() {
            if(windowOnly) {
                ctx.drawImage(video,0,0,w,h);
            } else {
                const sx=video.videoWidth/screenW, sy=video.videoHeight/screenH;
                ctx.drawImage(video,x*sx,y*sy,w*sx,h*sy,0,0,w,h);
                if (!guarded(markers)) {
                    if(armed) lost++;
                    return;
                }
            }
            out.drawImage(fixture,0,0);
            samples++;
        }
        pump();
        window.timer=setInterval(pump,70);
        const stream=crop.captureStream(15);
        const display=stream.getVideoTracks()[0];
        display.contentHint='detail';
        const sender=peer.addTrack(display,stream);
        const params=sender.getParameters();
        params.degradationPreference="maintain-resolution";
        params.encodings[0].maxBitrate=8000000;
        await sender.setParameters(params);
        window.started=true;
    } catch(e) {fail=e.name+' '+e.message}
}
function record() {
    recorder=new MediaRecorder(video.srcObject,{mimeType:'video/webm;codecs=vp8',videoBitsPerSecond:4000000});
    recorder.ondataavailable=e=>{if(e.data.size)blobs.push(e.data)};
    recorder.start(300);
}
async function finish(){
    await new Promise(resolve=>{recorder.onstop=resolve;recorder.stop()});
    const blob=new Blob(blobs,{type:'video/webm'});
    return await new Promise(resolve=>{
        const reader=new FileReader();
        reader.onload=()=>resolve(reader.result.split(',')[1]);
        reader.readAsDataURL(blob);
    });
}
function received() {
    if(!video.videoWidth)return null;
    fixture.width=video.videoWidth;
    fixture.height=video.videoHeight;
    ctx.drawImage(video,0,0);
    return fixture.toDataURL('image/png').split(',')[1];
}
async function stats() {
    const all=await peer.getStats();
    const result=[...all.values()].find(x=>x.type==='inbound-rtp' && x.kind==='video');
    return result?[result.framesDecoded,result.bytesReceived,result.packetsLost]:null;
}
function stop() {
    clearInterval(window.timer);
    if(source) for (const track of source.getTracks()) track.stop();
    peer.close();
}
