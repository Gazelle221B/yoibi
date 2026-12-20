// A hidden document may get no animation callbacks. Keep the active crew's
// simulation ticking, with one outstanding message even when the OS suspends
// the tab. No game state, keys or device identifiers leave the main thread.
let timer = null, pending = false;
onmessage = ({data}) => {
  if (data === 'stop') {
    clearInterval(timer);
    timer = null;
    pending = false;
  } else if (data === 'ack') {
    pending = false;
  } else if (data === 'start' && timer === null) {
    timer = setInterval(() => {
      if (!pending) {pending=true;postMessage(0);}
    }, 50);
  }
};
