// A loopback-only bench. Preserve the UDP port, ICE credentials and extensions.
// Reject mDNS, IPv6, TURN, TCP and any related address before passing to ICE.
export function loopbackCandidate(candidate) {
  if (typeof candidate !== 'string' || /[\r\n]/.test(candidate)) return;
  const p = candidate.trim().split(/[ \t]+/);
  if (!/^candidate:\S+$/i.test(p[0]) || p[2]?.toLowerCase() !== 'udp' ||
      p[6] !== 'typ' || p[7] !== 'host' || !/^\d{1,5}$/.test(p[5]) ||
      Number(p[5]) < 1 || Number(p[5]) > 65535 || p.some(x => /^raddr$/i.test(x))) return;
  const address = p[4].split('.');
  if (address.length !== 4 || address.some(x => !/^\d{1,3}$/.test(x) || Number(x) > 255)) return;
  p[4] = '127.0.0.1';
  return p.join(' ');
}

export function loopbackSdp(sdp, counters) {
  return sdp.replace(/^a=(?:candidate:|remote-candidates:)[^\r\n]*(?:\r\n?|\n|$)/gim, line => {
    const mapped = loopbackCandidate(line.slice(2).trim());
    if (!mapped) return '';
    counters.inlineCandidates++;
    return 'a=' + mapped + '\r\n';
  });
}
