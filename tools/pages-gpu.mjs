// Installed by both Pages playtests before boot. Observe the adapter and
// actual queue submissions without replacing devices or simulation clocks.
export function measurePageGpu() {
  const meter = window.pagesGpu = {submissions:0,adapter:null};
  if (!self.GPUAdapter || !self.GPUQueue) return;
  const request = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = async function(...args) {
    const device = await request.apply(this,args);
    meter.adapter = {vendor:this.info.vendor,
      isFallback:this.info.isFallbackAdapter ?? this.isFallbackAdapter};
    return device;
  };
  const submit = GPUQueue.prototype.submit;
  GPUQueue.prototype.submit = function(...args) {
    const result = submit.apply(this,args);
    meter.submissions++;
    return result;
  };
}
