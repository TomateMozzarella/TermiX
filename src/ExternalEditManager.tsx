import { ChevronDown } from "lucide-react";
import { createPortal } from "react-dom";
import { useEffect, useRef, useState } from "react";
import { useCloseGuard } from "./windowClosing";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { editorApi, type RecoveredCopy } from "./services/editors";
import { Modal, useConfirmation } from "./Modal";
import { remoteText, type RemoteKey } from "./remoteText";
import type { Language } from "./i18n";
type Copy={id:string;token:string;path:string;localPath:string;digest:string;disconnected?:boolean;text?:string;pendingDigest?:string};
export function ExternalEditManager({request,language,onHandled,reminders=true}: {request:{id:string;path:string;nonce:string}|null;language:Language;onHandled:(nonce:string)=>void;reminders?:boolean}) {
 const confirmation = useConfirmation(language);
 const [localCopy, setLocalCopy] = useState<Copy | null>(null);
 const [recovered, setRecovered] = useState<RecoveredCopy[]>([]);
 const [showRecovery, setShowRecovery] = useState(false);
 const [recoveryError, setRecoveryError] = useState(false);
 const [discardError, setDiscardError] = useState("");
 const [discarding, setDiscarding] = useState(false);
 useEffect(() => {
  let active = true;
  void editorApi.recoveryCopies().then(value => {
   if (active) setRecovered(value);
  }).catch(() => { if (active) setRecoveryError(true); });
  return () => { active = false; };
 }, []);
 const tr=(en:string,de:string)=>language==="de"?de:en;
 async function discard(item: RecoveredCopy) {
  if (discarding || item.active) return;
  const prompt = tr("Close the external editor first. Permanently delete this local working copy and its unsaved changes?",
   "Schließe zuerst den externen Editor. Diese lokale Arbeitskopie und ihre ungespeicherten Änderungen dauerhaft löschen?");
  if (!await confirmation.confirm(`${prompt}\n\n${item.localPath}`)) return;
  setDiscarding(true);
  setDiscardError("");
  try {
   await editorApi.discardRecovery(item.id);
   setRecovered(old => old.filter(copy => copy.id !== item.id));
  } catch (error) {
   setDiscardError(String(error));
  } finally { setDiscarding(false); }
 }
 const [copies,setCopies]=useState<Copy[]>([]),[review,setReview]=useState<string|null>(null),[error,setError]=useState(""),[busy,setBusy]=useState(false),[showFiles,setShowFiles]=useState(false);
 const snoozed=useRef(new Map<string,string|undefined>());
 const current=useRef(copies);current.current=copies;const openingPaths=useRef(new Set<string>()),opening=useRef(new Set<string>()),alive=useRef(true),polling=useRef(false), failed=useRef(new Set<string>());
 useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);
 useEffect(()=>{if(!request||opening.current.has(request.nonce))return;const pathKey=request.id+"|"+request.path;if(openingPaths.current.has(pathKey)){onHandled(request.nonce);return;}openingPaths.current.add(pathKey);opening.current.add(request.nonce);let token="";
  void(async()=>{try{const existing=current.current.find(c=>c.id===request.id&&c.path===request.path);if(existing){if(reminders)setShowFiles(true);return;}if(current.current.length>=8)throw "editor_limit";
   const doc=await editorApi.open(request.id, request.path);token=doc.token;const {digest, localPath}=await editorApi.external(request.id, token);
   if(!alive.current){await editorApi.close(request.id, token);return;}setCopies(old=>[...old,{id:request.id,token,path:doc.path,localPath,digest}]);token="";
  }catch(e){if(alive.current)setError(String(e));if(token)void editorApi.close(request.id, token).catch(()=>{});}finally{openingPaths.current.delete(pathKey);opening.current.delete(request.nonce);onHandled(request.nonce);}})();
 },[request?.nonce]);
 useEffect(()=>{async function check(force=false){if(polling.current||!alive.current||document.hidden||(!force&&!document.hasFocus()))return;polling.current=true;try{for(const c of current.current){if(failed.current.has(c.id+c.token))continue;try{let state=await editorApi.state(c.id, c.token, c.digest);if(!alive.current)return;if(state.text!==null){await new Promise(resolve=>setTimeout(resolve,200));const stable=await editorApi.state(c.id, c.token, c.digest);if(stable.digest!==state.digest||!alive.current||!current.current.some(x=>x.id===c.id&&x.token===c.token))continue;state=stable;setCopies(old=>old.map(x=>x.token===c.token&&x.id===c.id?{...x,digest:state.digest,text:state.text!,pendingDigest:state.digest}:x));setReview(key=>key??c.token);}}catch(e){const code = String(e);
    if (code === "ssh_closed" || code === "editor_closed") {
      failed.current.add(c.id + c.token);
      if (alive.current) {
        setCopies(old => old.map(item => item.token === c.token && item.id === c.id ? {...item, disconnected: true} : item));
        setReview(key => key === c.token ? null : key);
      }
    } else if (alive.current && code !== "editor_local_changed") setError(code);}}}finally{polling.current=false;}}
  const focus=()=>void check();window.addEventListener("focus",focus);document.addEventListener("visibilitychange",focus);let stopNative:(()=>void)|undefined,cancelled=false;try{void getCurrentWindow().onFocusChanged(event=>{if(event.payload)void check(true);}).then(fn=>{if(cancelled)fn();else stopNative=fn;}).catch(()=>{});}catch{/* browser */}const timer=setInterval(focus,4000);return()=>{cancelled=true;stopNative?.();clearInterval(timer);window.removeEventListener("focus",focus);document.removeEventListener("visibilitychange",focus);};},[]);
 useCloseGuard(()=>current.current.length?tr("Close TermiX? External files may still contain changes not transferred to the server.","TermiX schließen? Externe Dateien können noch nicht übertragene Änderungen enthalten."):null);
 const copy=copies.find(c=>c.token===review&&c.text!==undefined&&!c.disconnected);
 async function upload(c:Copy){setBusy(true);setError("");const text=c.text!,digest=c.pendingDigest;try{await editorApi.save(c.id, c.token, text);setCopies(old=>old.map(x=>x.id===c.id&&x.token===c.token&&x.pendingDigest===digest?{...x,text:undefined,pendingDigest:undefined}:x));setReview(null);}catch(e){setError(String(e));}finally{setBusy(false);}}
 async function close(c: Copy) {
  const remove = await confirmation.confirm(tr(
   "Remove this local working copy? Changes not transferred to the server will be lost.",
   "Lokale Arbeitskopie entfernen? Nicht übertragene Änderungen gehen verloren.",
  ));
  if (!remove) return;
  setBusy(true);
  try {
   await editorApi.close(c.id, c.token, true);
   setCopies(old => old.filter(x => x !== c));
  } catch (e) {
   setError(String(e));
   if (failed.current.has(c.id + c.token)) setCopies(old => old.filter(x => x !== c));
  } finally { setBusy(false); }
 }
 const pending=copies.filter(c=>c.text!==undefined);
 useEffect(()=>{for(const key of snoozed.current.keys())if(!copies.some(c=>c.token===key))snoozed.current.delete(key);if(!review){const next=copies.find(c=>!c.disconnected&&c.text!==undefined&&snoozed.current.get(c.token)!==c.pendingDigest);if(next)setReview(next.token);}},[copies,review]);
 const later=()=>{if(copy)snoozed.current.set(copy.token,copy.pendingDigest);setReview(null);};
 const statusHost = document.getElementById("external-files-slot");
 return <>{confirmation.dialog}
 {statusHost && (recovered.length > 0 || recoveryError) && createPortal(
  <button className="recovery-status" onClick={() => setShowRecovery(true)}>
   {tr("Recovered files", "Wiederherstellbare Dateien")} · {recovered.length}
  </button>, statusHost)}
 {showRecovery && <Modal title={tr("Recovered external editor files", "Wiederherstellbare externe Editor-Dateien")} closeLabel={tr("Close", "Schließen")} onClose={() => setShowRecovery(false)}>
  <p>{tr("Local working copies from earlier sessions are available at these paths. Open them manually to recover changes and compare them with the current server version.", "Lokale Arbeitskopien früherer Sitzungen sind unter diesen Pfaden verfügbar. Öffne sie manuell, um Änderungen wiederherzustellen und mit der aktuellen Serverversion zu vergleichen.")}</p>
  {recoveryError && <p role="alert">{tr("Recovery files could not be listed.", "Wiederherstellbare Dateien konnten nicht angezeigt werden.")}</p>}
  {discardError && <p role="alert">{remoteText(language, discardError as RemoteKey)}</p>}
  <div className="recovery-list">{recovered.map(item => <div key={item.id}>
   <label className="field">{item.remotePath}<input readOnly value={item.localPath}/></label>
   <button className="btn secondary" disabled={discarding || item.active} onClick={() => void discard(item)}>
    {item.active ? tr("In use", "In Verwendung") : tr("Discard local copy", "Lokale Kopie verwerfen")}
   </button>
  </div>)}</div>
 </Modal>}
 {statusHost && ((reminders&&copies.length>0)||error)&&createPortal(<aside className="external-status" aria-label={tr("External files","Externe Dateien")}><button aria-expanded={showFiles} onClick={()=>setShowFiles(v=>!v)}>{tr("External files","Externe Dateien")} · {copies.length}{pending.length?` (${pending.length} ${tr("changed","geändert")})`:""}<ChevronDown size={16} aria-hidden="true"/></button><div className="external-files-popover" hidden={!showFiles && !error}>{reminders&&showFiles&&copies.map(c=><div key={c.id+c.token}><span title={c.path}>{c.path}</span><button onClick={()=>setLocalCopy(c)}>{tr("Local copy","Lokale Kopie")}</button>{!c.disconnected&&c.text!==undefined&&<button onClick={()=>setReview(c.token)}>{tr("Review changes","Änderungen prüfen")}</button>}{c.disconnected
   ? <button onClick={()=>{setCopies(old=>old.filter(item=>item.token!==c.token||item.id!==c.id));setReview(key=>key===c.token?null:key);}}>{tr("Hide reminder","Hinweis ausblenden")}</button>
   : <button disabled={busy} onClick={()=>void close(c)}>{tr("Finish editing","Bearbeitung beenden")}</button>}</div>)}{error&&<p role="alert">{remoteText(language,error as RemoteKey)}<button onClick={()=>setError("")}>{tr("Dismiss","Schließen")}</button></p>}</div></aside>, statusHost)}
 {localCopy && <Modal title={tr("Local working copy","Lokale Arbeitskopie")} closeLabel={tr("Close","Schließen")} onClose={()=>setLocalCopy(null)}>
  <label className="field">{tr("Local file path","Lokaler Dateipfad")}<input readOnly value={localCopy.localPath}/></label>
  {localCopy.disconnected && <p>{tr("The SSH session ended. You can recover the file from this path.", "Die SSH-Sitzung wurde beendet. Die Datei liegt weiterhin unter diesem Pfad.")}</p>}
 </Modal>}
 {copy&&<Modal title={tr("Transfer external changes?","Externe Änderungen übertragen?")} closeLabel={tr("Close transfer prompt","Übertragungsabfrage schließen")} busy={busy} onClose={later} footer={<><button className="btn secondary" disabled={busy} onClick={later}>{tr("Later","Später")}</button><button className="btn primary" disabled={busy} onClick={()=>void upload(copy)}>{tr("Transfer to server","Auf Server übertragen")}</button></>}><p>{copy.path}</p><p>{tr("Your external editor saved changes. Transfer this version to the server? Server conflicts still block overwriting.","Dein externer Editor hat Änderungen gespeichert. Diese Version auf den Server übertragen? Bei Konflikten wird das Überschreiben weiterhin blockiert.")}</p><textarea className="external-review" readOnly aria-label={tr("Changed file preview","Vorschau der Änderungen")} value={copy.text}/>{error&&<p role="alert">{remoteText(language,error as RemoteKey)}</p>}</Modal>}</>;
}
