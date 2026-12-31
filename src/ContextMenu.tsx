import {useEffect,useRef,useState} from "react";
import type { LucideIcon } from "lucide-react";
import {createPortal} from "react-dom";
type Item={label:string; heading?:boolean; icon?:LucideIcon;shortcut?:string;action?:()=>void;disabled?:boolean;children?:Item[];swatches?:{label:string;colour:string;selected:boolean;action:()=>void}[]};
export function ContextMenu({x,y,items,onClose,owner=document}:{x:number;y:number;items:Item[];onClose:()=>void;owner?:Document}){
 const viewWindow = owner.defaultView ?? window;
 const root=useRef<HTMLDivElement>(null),[view,setView]=useState<Item|null>(null);const visible=view?.children??items;
 const [keyboardNavigation, setKeyboardNavigation] = useState(false);
 const left = Math.max(8, Math.min(x, viewWindow.innerWidth - 290));
 const top = Math.max(8, Math.min(y, viewWindow.innerHeight - (visible.length + 1) * 44 - 16));
 const origin = `${Math.max(0, Math.min(280, x - left))}px ${Math.max(0, y - top)}px`;
 useEffect(()=>{const previous=owner.activeElement as HTMLElement|null;const close=(e:PointerEvent)=>{if(!root.current?.contains(e.target as Node))onClose();};owner.addEventListener("pointerdown",close);return()=>{owner.removeEventListener("pointerdown",close);queueMicrotask(()=>{if(previous?.isConnected&&owner.activeElement===owner.body)previous.focus();});};},[]);
 useEffect(()=>{root.current?.querySelector<HTMLButtonElement>("button:not([disabled])")?.focus();},[view]);
 return createPortal(<div className="session-menu anchored-context-menu" role="menu" data-keyboard-navigation={keyboardNavigation} aria-label={view?.label} ref={root} style={{position:"fixed",left,top,transformOrigin:origin,width:280,maxHeight:"calc(100dvh - 16px)",overflowY:"auto",zIndex:90}} onContextMenu={e=>e.preventDefault()} onKeyDown={e=>{if(e.key==="Escape"||e.key==="ArrowLeft"){e.preventDefault();e.stopPropagation();if(view)setView(null);else onClose();}if(e.key==="Tab"){e.preventDefault();e.stopPropagation();onClose();}if(e.key==="ArrowDown"||e.key==="ArrowUp"){e.preventDefault();setKeyboardNavigation(true);const buttons=[...root.current!.querySelectorAll<HTMLButtonElement>("button:not([disabled])")],i=buttons.indexOf(owner.activeElement as HTMLButtonElement);buttons[(i+(e.key==="ArrowDown"?1:buttons.length-1))%buttons.length]?.focus();}}}>
 {view&&<button role="menuitem" className="menu-back" onClick={()=>setView(null)}>← {view.label}</button>}
 {visible.map(item=>item.heading?<div key={item.label} className="menu-section-label" role="presentation">{item.label}</div>:item.swatches?<div className="menu-colours" role="group" aria-label={item.label} key={item.label}><span>{item.label}</span><div>{item.swatches.map(s=><button key={s.label} role="menuitemradio" aria-checked={s.selected} aria-label={s.label} title={s.label} onClick={()=>{onClose();s.action();}}><i style={{background:s.colour}}/></button>)}</div></div>:<button role="menuitem" key={item.label} disabled={item.disabled} aria-keyshortcuts={item.shortcut?.replace("Ctrl+", "Control+")} aria-haspopup={item.children?"menu":undefined} onClick={()=>{if(item.children)setView(item);else{onClose();item.action?.();}}}>{item.icon && <item.icon size={16} aria-hidden="true"/>}{item.label}{item.shortcut && <kbd className="menu-shortcut" aria-hidden="true">{item.shortcut}</kbd>}{item.children&&<span aria-hidden="true" className="menu-arrow">›</span>}</button>)}
 </div>,owner.body);
}
