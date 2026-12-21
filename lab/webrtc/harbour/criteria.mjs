// Named sizes count escorts only. The player is one additional MistLib node.
export const STAGES = Object.freeze([0,3,5,7,9,11]);
export const SERIES = Object.freeze([0,3,5,7,5,7]);
export const SAMPLE_MS = 20000;

export function accepts(run) {
  const {escorts:n,frame:f,rtc,network}=run;
  if (!STAGES.includes(n)||run.complete!==true||!f||!rtc||!network) return false;
  if (run.workers!==4||run.gpu?.isFallback!==false||run.pixels?.[0]!==1366||run.pixels?.[1]!==768) return false;
  if (!(f.elapsedMs>=SAMPLE_MS&&f.intervals>=1188&&f.p95>0&&f.p95<=16.9&&
      f.over33>=0&&f.over33<=1&&f.frames>=f.intervals-1&&f.submissions>=f.frames-1)) return false;
  if ((rtc.unmatched??0)!==0||(rtc.other??0)!==0) return false;
  if (rtc.overflow!==0||rtc.expired!==0||rtc.host!==rtc.connections||
      network.linked!==n||network.verified!==n||f.minLinks!==n||f.missed!==0) return false;
  if (!n) return rtc.connections===0;
  return run.verifiedMs>0&&run.verifiedMs<=20000&&run.hornMs>0&&run.hornMs<6000&&
    run.links===n&&run.near===1&&rtc.connections>=n*2&&f.samples>=190&&
    Number.isFinite(f.ageP95)&&f.ageP95>=0&&f.ageP95<=500;
}
