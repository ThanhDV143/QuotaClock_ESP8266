import { useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./style.css";

type Face = "digital" | "analog" | "simple" | "weather" | "forecast" | "photo" | "flip" | "developer";
type Config = { revision:number; face:Face; brightness:number; night_brightness:number; night_start:number; night_end:number; night_enabled:boolean; hour12:boolean; timezone:string; accent:number };
type Preferences = { schema:1; codex:boolean; claude:boolean; tray:boolean };
type QuotaWindow = { key:string; duration_seconds:number|null; used_percent:number|null; reset_at:number|null };
type Provider = { name:string; enabled:boolean; installed:boolean; signed_in:boolean; state:string; windows:QuotaWindow[]; observed_at:number|null };
type ClockState = { config:Config; storage_ready:boolean; heap:number; time_ok:boolean };
type View = { prefs:Preferences; warning:string|null; state:string|null; address:string|null; device:string|null; firmware:string|null; lan_ota:boolean; clock:ClockState|null; providers:Provider[]; autostart:boolean };
type Discovery = { mode:"upstream" | "compatible"; version:string; device?:string; pin_pairing?:boolean };
type DiscoveredClock = { address:string; device:string; version:string; pin_pairing:boolean };
type PinChallenge = { device:string; nonce:string; expires:number };
type SystemSample = { cpu:number; memory_used:number; memory_total:number };
type Page = "Overview" | "Display" | "Device" | "Sources" | "Settings";
const faces: [Face,string][] = [["digital","Digital"],["analog","Analog"],["simple","Simple"],["developer","Developer"],["weather","Weather"],["forecast","Forecast"],["photo","Photo"],["flip","Flip"]];
const zones = [
  ["ICT-7","Hà Nội · UTC+7","Asia/Ho_Chi_Minh"],["UTC0","UTC","UTC"],["JST-9","Tokyo","Asia/Tokyo"],["SGT-8","Singapore","Asia/Singapore"],
  ["AEST-10AEDT,M10.1.0,M4.1.0/3","Sydney","Australia/Sydney"],["GMT0BST,M3.5.0/1,M10.5.0","London","Europe/London"],
  ["CET-1CEST,M3.5.0/2,M10.5.0/3","Paris · Berlin","Europe/Paris"],["EST5EDT,M3.2.0,M11.1.0","New York","America/New_York"],
  ["PST8PDT,M3.2.0,M11.1.0","Los Angeles","America/Los_Angeles"],
];
const base: Config = { revision:0, face:"developer", brightness:60, night_brightness:15, night_start:22, night_end:7, night_enabled:false, hour12:false, timezone:"ICT-7", accent:0xffff };
const emptyPrefs: Preferences = { schema:1, codex:false, claude:false, tray:false };
const demo: Provider[] = [
  { name:"Codex", enabled:true, installed:true, signed_in:true, state:"Demo", observed_at:null, windows:[
    {key:"primary",duration_seconds:18000,used_percent:43,reset_at:null},
    {key:"secondary",duration_seconds:604800,used_percent:15,reset_at:null},
  ]},
  { name:"Claude", enabled:true, installed:true, signed_in:true, state:"Demo", observed_at:null, windows:[
    {key:"primary",duration_seconds:18000,used_percent:24,reset_at:null},
    {key:"secondary",duration_seconds:604800,used_percent:34,reset_at:null},
  ]},
];
const empty: View = { prefs:emptyPrefs, warning:null, state:null, address:null, device:null, firmware:null, lan_ota:false, clock:null,
 providers:[{name:"Codex", enabled:false, installed:false, signed_in:false, state:"Disabled", windows:[], observed_at:null},
 {name:"Claude", enabled:false, installed:false, signed_in:false, state:"Disabled", windows:[], observed_at:null}], autostart:false };

function duration(seconds:number|null) {
  if (!seconds) return "Window";
  if (seconds % 86400 === 0) return seconds / 86400 + "d";
  if (seconds % 3600 === 0) return seconds / 3600 + "h";
  return Math.max(1,Math.round(seconds / 60)) + "m";
}
function reset(window:QuotaWindow, epoch:number) {
  if (window.reset_at === null) return "Reset time unavailable";
  const mins = Math.ceil((window.reset_at - epoch)/60);
  if (mins <= 0) return "Awaiting refresh";
  if (mins >= 1440) return "Resets in " + Math.floor(mins/1440) + "d " + Math.floor(mins%1440/60) + "h";
  return "Resets in " + Math.floor(mins/60) + "h " + (mins%60) + "m";
}
function QuotaRows({provider,epoch}: {provider:Provider;epoch:number}) {
  return <div className="quota-rows">{provider.windows.map(window => {
    const remaining = window.used_percent === null ? null : 100-window.used_percent;
    return <div className="quota-row" key={window.key}>
      <div className="quota-label"><span>{duration(window.duration_seconds)} window</span><strong>{remaining === null ? "—" : remaining + "%"}<small> left</small></strong></div>
      <div className="progress" role="meter" aria-label={duration(window.duration_seconds)+" quota remaining"} aria-valuemin={0} aria-valuemax={100} aria-valuenow={remaining ?? undefined}>
        <div style={{width:(remaining ?? 0)+"%"}} className={remaining !== null && remaining < 20 ? "low" : ""} />
      </div>
      <small className="muted">{reset(window,epoch)}</small>
    </div>;
  })}</div>;
}
function previewSpan(seconds:number|null, verbose:boolean) {
  if (!seconds) return "?";
  const mins = Math.round(seconds / 60);
  if (mins >= 1440 && mins % 1440 === 0) {
    const d = mins / 1440;
    return verbose && d === 7 ? "7d weekly" : d + (verbose ? "d window" : "d");
  }
  if (mins >= 60 && mins % 60 === 0) {
    const h = mins / 60;
    return verbose && h === 5 ? "5h session" : h + (verbose ? "h window" : "h");
  }
  return mins + "m";
}
function previewReset(window:QuotaWindow, epochSec:number, verbose:boolean) {
  if (window.reset_at === null) return "";
  if (window.reset_at <= epochSec) return verbose ? "Reset due" : "due";
  const mins = Math.floor((window.reset_at - epochSec) / 60);
  const prefix = verbose ? "Resets " : "";
  if (mins >= 1440) return prefix + Math.floor(mins / 1440) + "d " + Math.floor((mins % 1440) / 60) + "h";
  return prefix + Math.floor(mins / 60) + "h " + (mins % 60) + "m";
}
function ClockPreview({config,providers,previewDemo,wallpaper}: {config:Config;providers:Provider[];previewDemo:boolean;wallpaper?:string|null}) {
  const [epoch,setEpoch] = useState(Date.now());
  useEffect(()=>{ const timer=window.setInterval(()=>setEpoch(Date.now()),1000); return ()=>window.clearInterval(timer); },[]);
  const supportedZone = zones.find(([zone])=>zone===config.timezone)?.[2];
  const timeZone = supportedZone ?? "UTC";
  const date = new Date(epoch);
  const epochSec = Math.floor(epoch / 1000);
  const time = new Intl.DateTimeFormat("en-GB",{hour:"2-digit",minute:"2-digit",timeZone,hour12:config.hour12}).format(date);
  const day = new Intl.DateTimeFormat("en-GB",{weekday:"short",day:"2-digit",month:"short",timeZone}).format(date).replace(",","").toUpperCase();
  const parts = new Intl.DateTimeFormat("en-GB",{hour:"numeric",minute:"numeric",second:"numeric",hourCycle:"h23",timeZone}).formatToParts(date);
  const hour=Number(parts.find(p=>p.type==="hour")?.value ?? 0), minute=Number(parts.find(p=>p.type==="minute")?.value ?? 0);
  const visible = (previewDemo ? demo : providers).filter(p=>p.windows.length);
  const devActive = config.face === "developer" && visible.length > 0;
  const anyFresh = visible.some(p => previewDemo || p.state.toLowerCase() === "fresh");
  return <div className="clock-outer" style={{"--face-accent":"#ffffff"} as CSSProperties}>
    <div className={"clock-screen "+(devActive ? "developer" : config.face === "developer" ? "simple" : config.face)}>
      {config.face === "photo" && wallpaper && <img className="clock-photo" alt="Prepared clock wallpaper" src={wallpaper}/>}
      {config.face === "analog" ? <div className="analog-face">
        {[0,1,2,3,4,5,6,7,8,9,10,11].map(i=><i key={i} style={{transform:"rotate("+i*30+"deg)"}} />)}
        <span className="hand hour" style={{transform:"rotate("+ (hour*30+minute/2)+"deg)"}} />
        <span className="hand minute" style={{transform:"rotate("+minute*6+"deg)"}} />
        <span className="hand-center" />
      </div> : devActive ? <>
        <div className="dev-head">
          <time>{supportedZone ? time : "--:--"}</time>
          <div className="dev-meta">
            <span>{supportedZone ? day : "SET TZ"}</span>
            <small className={anyFresh ? "live" : "stale"}><i/>{anyFresh ? "LIVE" : "STALE"}</small>
          </div>
        </div>
        <div className={"dev-cards "+(visible.length === 1 ? "single" : "stacked")}>
          {visible.map(p => {
            const isClaude = p.name.toLowerCase() === "claude";
            const isFresh = previewDemo || p.state.toLowerCase() === "fresh";
            const single = visible.length === 1;
            return <div className={"dev-card"+(isClaude ? " claude" : "")} key={p.name}>
              <header>
                <i className="dev-stripe"/>
                <b>{p.name.toUpperCase()}</b>
                <small className={isFresh ? "" : "stale"}>{isFresh ? (single ? "QUOTA LEFT" : "LEFT") : "STALE"}</small>
              </header>
              {p.windows.map(w => {
                const rem = w.used_percent === null ? null : 100 - w.used_percent;
                const level = rem === null ? "muted" : rem <= 10 ? "crit" : rem <= 20 ? "warn" : "";
                const rst = previewReset(w, epochSec, single);
                return <div className="dev-row" key={w.key}>
                  <div className="dev-row-top">
                    <div className="dev-row-label">
                      <span>{previewSpan(w.duration_seconds, single)}</span>
                      {rst && <small>{rst}</small>}
                    </div>
                    <strong className={level}>{rem === null ? "--" : rem + "%"}</strong>
                  </div>
                  <div className="dev-bar"><b className={level} style={{width:(rem ?? 0)+"%"}}/></div>
                </div>;
              })}
            </div>;
          })}
        </div>
      </> : <>
        <div className="clock-top"><time>{supportedZone ? time : "--:--"}</time><span>{supportedZone ? day : "Set preview timezone"}</span></div>
        {(config.face==="weather" || config.face==="forecast") && <div className="clock-unavailable">Weather on device</div>}
        {config.face==="photo" && !wallpaper && <div className="clock-unavailable">Photo from clock storage</div>}
      </>}
    </div>
  </div>;
}

function Card({title,aside,children,klass=""}:{title:string;aside?:ReactNode;children:ReactNode;klass?:string}) {
  return <section className={"card "+klass}><div className="card-head"><h2>{title}</h2>{aside}</div>{children}</section>;
}
function Toggle({on,onClick,label,detail,disabled}: {on:boolean;onClick:()=>void;label:string;detail:string;disabled:boolean}) {
  return <div className="setting-row"><div><strong>{label}</strong><small>{detail}</small></div>
    <button className="switch" type="button" aria-label={label} role="switch" aria-checked={on} onClick={onClick} disabled={disabled}><span/></button>
  </div>;
}

function App() {
  const [page,setPage]=useState<Page>("Overview"), [view,setView]=useState<View>(empty);
  const [draft,setDraft]=useState<Config>(base), [previewDemo,setPreviewDemo]=useState(true);
  const [address,setAddress]=useState(""), [code,setCode]=useState(""), [trusted,setTrusted]=useState(true);
  const [found,setFound]=useState<Discovery|null>(null), [busy,setBusy]=useState(false);
  const [scanned,setScanned]=useState<DiscoveredClock[]>([]), [scanning,setScanning]=useState(false);
  const [pinSession,setPinSession]=useState<PinChallenge|null>(null), [pin,setPin]=useState(""), [autoDevFace,setAutoDevFace]=useState(true);
  const [setupSsid,setSetupSsid]=useState(""), [setupPass,setSetupPass]=useState("");
  const [error,setError]=useState(""), [message,setMessage]=useState(""), [confirm,setConfirm]=useState(false);
  const [hosted,setHosted]=useState(true), [epoch,setEpoch]=useState(Date.now()/1000);
  const [preset,setPreset]=useState("");
  const [wallpaper,setWallpaper]=useState<string|null>(null), [system,setSystem]=useState<SystemSample|null>(null);
  const loadedDevice=useRef<string|null>(null);
  const refresh=async()=>{ const current=await invoke<View>("view"); setView(current); setEpoch(Date.now()/1000); return current; };
  useEffect(()=>{
    let active=true;
    let unlisten: (()=>void)|undefined;
    invoke<View>("view").then(result=>{ if (!active) return; setView(result); if (result.clock) {setDraft({...result.clock.config,accent:0xffff});setPreviewDemo(false);} }).catch(()=>{if(active)setHosted(false);});
    listen("qc-state-changed", ()=>{ if (active) void refresh().catch(()=>{}); }).then(fn=>{ if (active) unlisten=fn; else fn(); }).catch(()=>{});
    const timer=window.setInterval(()=>{ if (!document.hidden) void refresh().catch(()=>{}); },15000);
    return ()=>{active=false;unlisten?.();window.clearInterval(timer);};
  },[]);
  useEffect(()=>{
    const id=view.device;
    if (id && id!==loadedDevice.current && view.clock) {
      setDraft({...view.clock.config,accent:0xffff});
      setPreviewDemo(false);
      loadedDevice.current=id;
    }
    if (!id) loadedDevice.current=null;
  },[view.device,view.clock]);
  const act=async(task:()=>Promise<void>,success?:string)=>{
    setBusy(true); setError(""); setMessage("");
    try { await task(); await refresh(); if(success)setMessage(success); }
    catch (failure) { setError(typeof failure==="string" ? failure : "QuotaClock could not finish this action."); await refresh().catch(()=>{}); }
    finally { setBusy(false); }
  };
  const setPref=(key:keyof Omit<Preferences,"schema">)=>void act(
    async()=>{await invoke("set_preferences",{prefs:{...view.prefs,[key]:!view.prefs[key]}});},"Settings saved."
  );
  const setField=<K extends keyof Config,>(key:K,value:Config[K])=>setDraft(old=>({...old,[key]:value}));
  const template = faces.find(([id])=>id===draft.face)?.[1] ?? "Digital";
  const synced = useMemo(()=>view.clock && JSON.stringify(view.clock.config)===JSON.stringify(draft),[view.clock,draft]);
  const demoView=previewDemo && !view.device;
  const providerRows = demoView ? demo : view.providers;
  const connecting = busy || !hosted;
  const paired = !!view.device;
  const runScan=async()=>{
    if (!hosted) return;
    setScanning(true); setError("");
    try { setScanned(await invoke<DiscoveredClock[]>("scan_clocks")); }
    catch { setScanned([]); }
    finally { setScanning(false); }
  };
  useEffect(()=>{
    if (page==="Device" && !paired && hosted) void runScan();
  },[page,paired,hosted]);
  const beginPinPair=(targetAddress:string,targetFound?:Discovery)=>{
    setAddress(targetAddress);
    if (targetFound) setFound(targetFound);
    setPin(""); setPinSession(null);
    void act(async()=>{
      const challenge=await invoke<PinChallenge>("start_pin_pairing",{address:targetAddress});
      setPinSession(challenge);
    },"Enter the 6-digit PIN shown on your clock.");
  };
  const pinDigits = pin.replace(/[\s-]/g,"");

  return <div className="shell">
    <aside className="rail">
      <div className="brand"><span className="logo" aria-hidden="true">◴</span><strong>QuotaClock</strong></div>
      <nav aria-label="Workspace">{(["Overview","Display","Device","Sources","Settings"] as Page[]).map((tab,i)=>(
        <button key={tab} aria-current={page===tab ? "page" : undefined} onClick={()=>{setPage(tab);setError("");setMessage("");}}>
          <span aria-hidden="true">{["◫","▣","◌","∿","⚙"][i]}</span>{tab}
        </button>
      ))}</nav>
      <div className="rail-device"><span className={"dot "+(view.state==="Online"?"on":"")}/><div><strong>{paired?"SD Pro Clock":"Clock offline"}</strong><small>{view.address??"Pair a device to sync"}</small></div></div>
    </aside>
    <main className="workspace">
      <header className="topbar"><div><h1>{page}</h1><p>{
        {Overview:"Clock and quota at a glance.",Display:"Choose a face and tune your desk display.",Device:"Pair and manage your SD Pro.",Sources:"Choose the quota sources that appear on your clock.",Settings:"Manage how QuotaClock runs on this PC."}[page]
      }</p></div><div className={"connection "+(view.state==="Online"?"connected":"")}><span className="dot"/>{view.state==="Online"?"Connected":"Offline"}</div></header>
      {!hosted && <p className="notice">Browser preview · device controls are available in the Windows app.</p>}
      {view.warning && <p className="notice" role="status">{view.warning}</p>}
      {error && <p className="notice error" role="alert">{error}</p>}
      {message && <p className="notice" role="status">{message}</p>}

      {page==="Overview" && <div className="grid">
        <Card title="Desk display" aside={<button className="quiet" onClick={()=>setPage("Display")}>Edit face ↗</button>} klass="preview-card">
          <ClockPreview config={draft} providers={view.providers} previewDemo={demoView} wallpaper={wallpaper}/>
          <div className="preview-caption"><span>{template} · 240 × 240</span><span>{demoView?"Demo preview":"Preview"}</span></div>
        </Card>
        <Card title="Quota remaining" aside={<button className="quiet" onClick={()=>setPage("Sources")}>Manage ↗</button>}>
          {providerRows.map(p=><article className="provider" key={p.name}>
            <div className="provider-head"><span className={"provider-icon "+p.name.toLowerCase()} aria-hidden="true">{p.name==="Codex"?"⌘":"✳"}</span><strong>{p.name}</strong><span className="badge">{p.state}</span></div>
            {p.windows.length ? <QuotaRows provider={p} epoch={epoch}/> : <p className="muted">Quota appears after the source is enabled and read.</p>}
          </article>)}
        </Card>
      </div>}

      {page==="Display" && <div className="grid">
        <Card title="Preview" aside={!paired && <label className="check"><input type="checkbox" checked={previewDemo} onChange={e=>setPreviewDemo(e.target.checked)}/>Demo quota</label>} klass="preview-card">
          <ClockPreview config={draft} providers={view.providers} previewDemo={demoView} wallpaper={wallpaper}/>
          <div className="preview-caption"><span>240 × 240 pixels</span><span>{synced ? "Applied" : "Draft"}</span></div>
        </Card>
        <Card title="Face settings" aside={view.clock && <small className="muted">Revision {view.clock.config.revision.toString(16)}</small>}>
          <div className="fields">
            <label>Clock face<select value={draft.face} onChange={e=>setField("face",e.target.value as Face)}>{faces.map(([id,name])=><option value={id} key={id}>{name}</option>)}</select></label>
            <label>Timezone<select value={draft.timezone} onChange={e=>setField("timezone",e.target.value)}>{!zones.some(([id])=>id===draft.timezone)&&<option value={draft.timezone}>Choose a supported timezone</option>}{zones.map(([id,name])=><option value={id} key={id}>{name}</option>)}</select></label>
            <label>Clock format<select value={draft.hour12?"12":"24"} onChange={e=>setField("hour12",e.target.value==="12")}><option value="24">24 hours</option><option value="12">12 hours</option></select></label>
            <label className="span">Brightness <output>{draft.brightness}%</output><input type="range" min="0" max="100" value={draft.brightness} onChange={e=>setField("brightness",+e.target.value)}/></label>
            <label className="span check"><input type="checkbox" checked={draft.night_enabled} onChange={e=>setField("night_enabled",e.target.checked)}/> Night brightness schedule</label>
            {draft.night_enabled && <><label>From hour<input type="number" min="0" max="23" value={draft.night_start} onChange={e=>setField("night_start",+e.target.value)}/></label><label>Until hour<input type="number" min="0" max="23" value={draft.night_end} onChange={e=>setField("night_end",+e.target.value)}/></label>
              <label className="span">Night brightness <output>{draft.night_brightness}%</output><input type="range" min="0" max="100" value={draft.night_brightness} onChange={e=>setField("night_brightness",+e.target.value)}/></label></>}
          </div>
          {(draft.face==="forecast"||draft.face==="weather")&&<p className="muted">Set the weather location from the clock’s setup Wi-Fi at 192.168.4.1.</p>}
          {draft.face==="photo"&&<>
            <p className="muted">Prepare a 240 × 240 JPEG here, then upload it from the Photos card on the clock’s setup Wi-Fi.</p>
            <div className="actions">
              <button className="secondary" disabled={connecting} onClick={()=>void act(async()=>{const file=await invoke<string|null>("import_wallpaper");if(file)setWallpaper(file);})}>Prepare photo</button>
              <button className="secondary" disabled={!wallpaper||connecting} onClick={()=>void act(async()=>{if(await invoke<boolean>("export_wallpaper"))setMessage("Prepared JPEG saved.");})}>Save JPEG</button>
              <button className="quiet" disabled={!wallpaper||connecting} onClick={()=>void act(async()=>{await invoke("clear_wallpaper");setWallpaper(null);})}>Clear preview</button>
            </div>
          </>}
          <div className="actions"><button className="secondary" disabled={!paired||connecting} onClick={()=>void act(async()=>setDraft({...(await invoke<ClockState>("clock_status")).config,accent:0xffff}),"Read the clock settings.")}>Reload from clock</button><button disabled={!paired||connecting||!!synced} onClick={()=>void act(async()=>setDraft({...(await invoke<ClockState>("apply_display",{config:{...draft,accent:0xffff}})).config,accent:0xffff}),"Display settings applied.")}>Apply to clock</button></div>
          <div className="preset-actions">
            <label>Local preset<select value={preset} onChange={e=>{setPreset(e.target.value);if(e.target.value){const item=localStorage.getItem("qc-preset-"+e.target.value);if(item)setDraft({...JSON.parse(item) as Config,revision:draft.revision});}}}><option value="">Select preset</option>{["Desk","Evening","Focus"].map(name=><option key={name}>{name}</option>)}</select></label>
            <button className="secondary" disabled={!preset} onClick={()=>{localStorage.setItem("qc-preset-"+preset,JSON.stringify(draft));setMessage("Preset saved on this PC.");}}>Save preset</button>
          </div>
        </Card>
      </div>}

      {page==="Device" && <div className="grid">
        <Card title={paired?"Paired clock":"Find your clock"} aside={paired ? <span className="badge">Paired</span> : <button className="quiet" disabled={scanning||connecting} onClick={()=>void runScan()}>{scanning?"Scanning…":"Scan Wi-Fi"}</button>}>
          {paired ? <>
            <dl><div><dt>Address</dt><dd>{view.address}</dd></div><div><dt>Identity</dt><dd>{view.device}</dd></div><div><dt>Firmware</dt><dd>{view.firmware}</dd></div><div><dt>Storage</dt><dd>{view.clock?.storage_ready?"Ready":"Unavailable"}</dd></div><div><dt>Free heap</dt><dd>{view.clock ? Math.round(view.clock.heap/1024)+" KiB" : "—"}</dd></div></dl>
            <button className="secondary" disabled={connecting} onClick={()=>void act(async()=>{await invoke("clock_status");},"Clock is reachable.")}>Check connection</button>
            {view.lan_ota && <button className="secondary" style={{marginLeft:8}} disabled={connecting} onClick={()=>void act(async()=>{const msg=await invoke<string>("update_clock_firmware"); setMessage(msg);})}>Update firmware</button>}
            <button className="quiet danger" disabled={connecting} onClick={()=>setConfirm(true)}>Unpair</button>
            {confirm && <div className="notice"><p>Unpairing clears live values and revokes this pairing code on the clock.</p><div className="actions"><button className="secondary" onClick={()=>setConfirm(false)}>Cancel</button><button disabled={connecting} onClick={()=>void act(async()=>{await invoke("unpair_clock");setConfirm(false);setFound(null);setPinSession(null);setPin("");setCode("");setDraft(base);setPreviewDemo(true);},"Device unpaired.")}>Unpair clock</button></div></div>}
          </> : <>
            {scanned.length > 0 && <div className="discovered-list">
              {scanned.map(item=><div className="discovered-item" key={item.device}>
                <div><strong>SD Pro · {item.device}</strong><small>{item.address} · v{item.version}</small></div>
                <button disabled={connecting} onClick={()=>{
                  const disc: Discovery = {mode:"compatible",device:item.device,version:item.version,pin_pairing:item.pin_pairing};
                  if (item.pin_pairing) beginPinPair(item.address, disc);
                  else { setAddress(item.address); setFound(disc); setPinSession(null); }
                }}>{item.pin_pairing ? "Connect" : "Select"}</button>
              </div>)}
            </div>}
            {!scanned.length && <p className="muted">{scanning ? "Searching your Wi-Fi network for QuotaClock…" : "No clock found automatically. Enter its IP address below or press Scan Wi-Fi."}</p>}

            {pinSession ? <>
              <div className="notice">Clock <b>{pinSession.device}</b> ({address}) is showing a 6-digit PIN.</div>
              <label>6-digit PIN<input className="pin-input" inputMode="numeric" autoComplete="off" maxLength={7} placeholder="123 456" value={pin} onChange={e=>setPin(e.target.value)}/></label>
              <label className="check"><input type="checkbox" checked={autoDevFace} onChange={e=>setAutoDevFace(e.target.checked)}/> Switch clock to Developer face after pairing</label>
              <label className="check"><input type="checkbox" checked={trusted} onChange={e=>setTrusted(e.target.checked)}/> Trusted private Wi-Fi network</label>
              <div className="actions">
                <button className="secondary" disabled={connecting} onClick={()=>beginPinPair(address)}>New PIN</button>
                <button disabled={!trusted||pinDigits.length!==6||connecting} onClick={()=>void act(async()=>{
                  const next=await invoke<ClockState>("finish_pin_pairing",{address,nonce:pinSession.nonce,pin:pinDigits,privateLan:trusted,enableDeveloperFace:autoDevFace});
                  setDraft(next.config);setPinSession(null);setPin("");setPreviewDemo(false);
                },"Clock paired.")}>Pair clock</button>
              </div>
            </> : <>
              <hr className="divider"/>
              <label>Manual IPv4 address<input placeholder="192.168.0.107" value={address} onChange={e=>{setAddress(e.target.value);setFound(null);setPinSession(null);}}/></label>
              <button className="secondary" disabled={!address.trim()||connecting} onClick={()=>void act(async()=>{
                const res=await invoke<Discovery>("discover_clock",{address});
                setFound(res);
                if (res.mode==="compatible" && res.pin_pairing) {
                  const challenge=await invoke<PinChallenge>("start_pin_pairing",{address});
                  setPinSession(challenge);
                  setMessage("Enter the 6-digit PIN shown on your clock.");
                }
              },undefined)}>Find clock</button>
              {found && <div className="notice">Firmware {found.version} · {found.mode==="compatible" ? (found.pin_pairing ? "Ready for 6-digit PIN pairing" : "Legacy 32-char pairing (update firmware for 6-digit PIN)") : "SmartClock-OSS detected. A tested QuotaClock firmware is required for live sync."}</div>}
              {found?.mode==="compatible" && !found.pin_pairing && <>
                <label>Pairing code<input type="password" autoComplete="off" spellCheck={false} placeholder="32 characters shown on the clock" value={code} onChange={e=>setCode(e.target.value)}/></label>
                <label className="check"><input type="checkbox" checked={trusted} onChange={e=>setTrusted(e.target.checked)}/> This is a trusted private LAN. Display data is signed and visible to peers on this network.</label>
                <button disabled={!trusted||code.trim().length!==32||connecting} onClick={()=>void act(async()=>{setDraft((await invoke<ClockState>("pair_clock",{address,code,privateLan:trusted})).config);setCode("");setPreviewDemo(false);},"Clock paired.")}>Pair clock</button>
              </>}
            </>}
          </>}
        </Card>
        <Card title="Setup new clock (Wi-Fi)">
          <p className="muted">For a clock showing <code>QuotaClock-XXXXXX</code>: join that Wi-Fi on your <b>phone</b> and open <code>http://192.168.143.98</code> (recommended if this PC uses Ethernet), or join it on this PC and send Wi-Fi below.</p>
          <label>Home Wi-Fi name (SSID)<input placeholder="MyHomeWiFi" value={setupSsid} onChange={e=>setSetupSsid(e.target.value)}/></label>
          <label>Home Wi-Fi password<input type="password" autoComplete="off" value={setupPass} onChange={e=>setSetupPass(e.target.value)}/></label>
          <div className="actions">
            <button className="secondary" disabled={!setupSsid.trim()||connecting} onClick={()=>void act(async()=>{const msg=await invoke<string>("setup_new_clock_wifi",{ssid:setupSsid,password:setupPass,tz:draft.timezone}); setSetupPass(""); setMessage(msg);})}>Send Wi-Fi &amp; pair</button>
          </div>
          <hr className="divider"/>
          <ol>
            <li>On home Wi-Fi, open <b>Device</b> — your clock appears automatically. Click <b>Connect</b>.</li>
            <li>Enter the <b>6-digit PIN</b> shown on the clock screen. Done!</li>
            <li>Future firmware updates run directly over home Wi-Fi via <b>Update firmware</b>.</li>
          </ol>
        </Card>
      </div>}

      {page==="Sources" && <div className="grid">
        {view.providers.map((provider,i)=>{
          const key = i===0?"codex":"claude";
          return <Card key={provider.name} title={provider.name} aside={<span className="badge">{provider.state}</span>}>
            <Toggle label={i===0?"Read Codex quota":"Read Claude quota"} detail={i===0?"Uses the official Codex CLI login (read-only RPC, 0 tokens).":"Refreshes via official Claude Code CLI every 10 min + passive statusline."} on={provider.enabled} disabled={connecting} onClick={()=>setPref(key)}/>
            {!provider.installed && <div className="notice">
              <p>{i===0?"Official Codex CLI":"Official Claude Code CLI"} is not installed on this PC.</p>
              <div className="actions">
                <button disabled={connecting} onClick={()=>void act(async()=>{const msg=await invoke<string>("install_provider_cli",{provider:key}); setMessage(msg);})}>Install {i===0?"Codex CLI":"Claude Code"}</button>
              </div>
            </div>}
            {provider.windows.length>0&&<QuotaRows provider={provider} epoch={epoch}/>}
            {provider.observed_at&&<p className="muted">Last received {new Date(provider.observed_at*1000).toLocaleString()}</p>}
            <div className="actions">
              {provider.installed && (provider.signed_in
                ? <button className="quiet danger" disabled={connecting} onClick={()=>void act(async()=>{const msg=await invoke<string>("signout_provider_cli",{provider:key}); setMessage(msg);})}>Log out</button>
                : <button className="secondary" disabled={connecting} onClick={()=>void act(async()=>{const msg=await invoke<string>("signin_provider_cli",{provider:key}); setMessage(msg);})}>Sign in</button>)}
              <button className="secondary" disabled={!provider.enabled||connecting} onClick={()=>void act(async()=>{await invoke("refresh_quota");})}>Refresh sources</button>
            </div>
          </Card>;
        })}
      </div>}

      {page==="Settings" && <div className="grid">
        <Card title="Startup and tray">
          <Toggle label="Start with Windows" detail="Launch QuotaClock when you sign in." on={view.autostart} disabled={connecting} onClick={()=>void act(async()=>{await invoke("set_autostart",{enabled:!view.autostart});},"Startup setting saved.")}/>
          <Toggle label="Keep running in the tray" detail="Closing the window keeps paired clock updates running." on={view.prefs.tray} disabled={connecting} onClick={()=>setPref("tray")}/>
        </Card>
        <Card title="Privacy & maintenance">
          <p>Quota snapshots stay on this PC and, when paired, on your clock. QuotaClock uses the signed-in official provider tools for authentication.</p>
          <p>Windows Credential Manager can restore the clock pairing after restart. Unpairing revokes the display key and clears its live values.</p>
          <button className="secondary" onClick={()=>setPage("Device")}>Manage paired clock</button>
        </Card>
        <Card title="PC diagnostics">
          {system && <dl><div><dt>CPU</dt><dd>{Math.round(system.cpu)}%</dd></div><div><dt>Memory</dt><dd>{(system.memory_used/2**30).toFixed(1)} / {(system.memory_total/2**30).toFixed(1)} GiB</dd></div></dl>}
          <button className="secondary" disabled={connecting} onClick={()=>void act(async()=>setSystem(await invoke<SystemSample>("system_sample")))}>Sample PC usage</button>
        </Card>
      </div>}
    </main>
  </div>;
}

createRoot(document.getElementById("root")!).render(<App/>);

