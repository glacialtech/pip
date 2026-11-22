'use strict';
const catalog = require('../skills/pc-game-understanding/profiles.json');
const normalize = (text) => String(text || '').toLowerCase().replace(/[^a-z0-9]+/g, ' ').trim();
const index = catalog.profiles.map((profile) => ({ profile, aliases: [...new Set([profile.id, profile.title, ...profile.aliases].map(normalize))] }));
function find(text) {
  const query = ` ${normalize(text)} `;
  const matches = index.flatMap(({ profile, aliases }) => {
    const alias = aliases.filter((a) => query.includes(` ${a} `)).sort((a, b) => b.length - a.length)[0];
    return alias ? [{ profile, alias }] : [];
  });
  // Prefer the sequel's longer title over a nested base-title match, but retain
  // independent titles in a comparison such as Minecraft versus Roblox.
  return matches.filter((m) => !matches.some((other) => other !== m && ` ${other.alias} `.includes(` ${m.alias} `))).map((m) => m.profile);
}
function lookup(query) {
  if (typeof query !== 'string' || !query.trim() || query.length > 256) throw new Error('Game query must be 1–256 characters. Use list for the title catalog.');
  const meta = { reviewedAt: catalog.reviewedAt, selection: catalog.selection, selectionSources: catalog.selectionSources };
  if (normalize(query) === 'list') return { ...meta, total: catalog.profiles.length, games: catalog.profiles.map(({ id, title }) => ({ id, title })) };
  const matches = find(query);
  return { ...meta, status: matches.length === 0 ? 'unknown' : matches.length === 1 ? 'matched' : 'ambiguous', totalMatches: matches.length,
    profiles: matches.slice(0, 3), note: 'Text matches are candidate knowledge profiles, not verified screen identification. Confirm visible game, mode and version before advice.' };
}
function hints(foreground) {
  const matches = find(`${foreground?.title || ''} ${foreground?.process || ''}`);
  return { source: 'foreground-text-only', confirmedIdentity: false, profiles: matches.slice(0, 3),
    note: 'Window text only suggests these profiles. Verify the image; a launcher, editor or video can mention a game without showing live play.' };
}
module.exports = { lookup, hints };
