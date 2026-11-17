'use strict';
// Per-user daily token accounting and the fair-use cap.

const today = () => new Date().toISOString().slice(0, 10); // UTC YYYY-MM-DD

function makeUsage(config, store) {
  const snapshot = (userId) => {
    const day = today();
    const u = store.getUsage(userId, day);
    const used = u.input + u.output;
    return { day, used, cap: config.dailyTokenCap, remaining: Math.max(0, config.dailyTokenCap - used), requests: u.requests };
  };
  const overCap = (userId) => snapshot(userId).remaining <= 0;
  const record = (userId, inputTokens, outputTokens) => store.addUsage(userId, today(), inputTokens, outputTokens);
  return { snapshot, overCap, record, today };
}

module.exports = { makeUsage, today };
