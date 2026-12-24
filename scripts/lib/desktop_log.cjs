// Reads a running desktop's JSON log.
const fs = require('node:fs');
module.exports = file => {
  if (!fs.existsSync(file)) return [];
  const text = fs.readFileSync(file, 'utf8');
  // A concurrent append may end halfway through a JSON record. Parse only
  // newline-terminated records; malformed complete records must still fail.
  return text.slice(0, text.lastIndexOf('\n') + 1).split(/\r?\n/).filter(Boolean).map(line => JSON.parse(line));
};
