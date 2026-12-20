// Optional paired fields preserve the signed bytes of earlier voyage records.
export const hasNight = record => Object.hasOwn(record, 'nightLamps') || Object.hasOwn(record, 'nightScore');
export function validNight(record) {
  return !hasNight(record) || (Number.isInteger(record.nightLamps) && record.nightLamps >= 0 &&
    record.nightLamps <= 20 && Number.isInteger(record.nightScore) &&
    record.nightScore >= 0 && record.nightScore <= 0xffffffff);
}
export function nightLabel(record) {
  if (!hasNight(record)) return '';
  const watch = ['初更', '二更', '三更', '四更', '五更'][Math.min(4, Math.floor(record.nightLamps / 4))];
  return (record.nightLamps === 20 ? '暁' : watch) + '　一夜 ' + record.nightLamps + ' / 20 灯　追加 ' + record.nightScore + ' 点';
}
