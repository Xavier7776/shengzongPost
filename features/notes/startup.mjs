// On a direct visit start the authenticated POST while React is downloading.
// Keep the promise on this document's script element only, never in storage.
export const startup=`(()=>{
  if(document.prerendering || location.pathname!=='/notes') return;
  const script=document.currentScript;
  const library=new URLSearchParams(location.search).get('view')==='library';
  const load=()=>fetch('/api/admin/notes/session'+(library?'':'?home=1'),{
    method:'POST',cache:'no-store',priority:'high',headers:{'Content-Type':'application/json'},body:'{}'
  });
  script.pendingSession=(navigator.locks?navigator.locks.request('study-session',load):load()).catch(()=>null);
})()`
