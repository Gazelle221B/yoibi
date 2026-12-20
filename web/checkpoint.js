// A second window must never replace the voyage open in the first one.
// Storage for that window lasts for the tab's lifetime, including reloads.
export async function voyageSlot(key, warning, locks = navigator.locks) {
  let release, owner = true, previous = null;
  const tabKey = key+'.tab';
  if (locks) {
    owner = await new Promise(resolve => {
      locks.request(key+'.owner', {ifAvailable:true}, lock => {
        resolve(!!lock);
        if(lock) return new Promise(done => { release = done; });
      }).catch(()=>resolve(false));
    });
  }
  let store, current;
  try {
    if (sessionStorage.getItem(tabKey) !== null) owner = false;
    store = owner ? localStorage : sessionStorage;
    current = owner ? key : tabKey;
    previous = store.getItem(current);
    if (!owner) warning('別の窓で航海中です。この窓の記録はタブを閉じるまで残ります');
  } catch {
    warning('このブラウザでは航海を保存できません');
  }
  const read = () => {
    try { return previous ?? localStorage.getItem(key); } catch { return null; }
  };
  let unreadable = false;
  return {
    read, protect(){unreadable=true;},
    write(encoded) {
      try {
        if (!store || unreadable || store.getItem(current)!==previous) return false;
        if (encoded!==previous) store.setItem(current,encoded);
        previous=encoded;
        return true;
      } catch {return false;}
    },
    close(){release?.();store=null;},
  };
}
