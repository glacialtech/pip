// Configured MCP HTTP connections. Credentials remain in the main process.
// Dual-era transport: 2026-07-28 discovery or the 2025-11-25 handshake.
'use strict';
const fs = require('fs');
const path = require('path');
const { randomUUID } = require('crypto');
const MODERN = '2026-07-28', LEGACY = '2025-11-25';
const clientInfo = { name: 'pip', version: '0.1.0' };
function endpoint(value) {
  const u = new URL(String(value || ''));
  if (!['http:', 'https:'].includes(u.protocol) || u.username || u.password) throw new Error('Use an HTTP(S) MCP endpoint without credentials in its URL.');
  if (u.protocol === 'http:' && !['localhost', '127.0.0.1', '[::1]'].includes(u.hostname)) throw new Error('Remote MCP connections require HTTPS. HTTP is supported for local servers.');
  return u.href;
}
function headerValue(value) { const text = typeof value === 'string' ? value : JSON.stringify(value); return /^[\x20-\x7e]*$/.test(text) ? text : ':base64:' + Buffer.from(text).toString('base64'); }
function validateArguments(schema, value, label = 'arguments', depth = 0) {
  if (depth > 10) throw new Error('Tool arguments are nested too deeply.');
  if (!schema || typeof schema !== 'object') return;
  if (schema.$ref) throw new Error('This tool uses an unresolved schema reference.');
  if (schema.enum && !schema.enum.some((item) => JSON.stringify(item) === JSON.stringify(value))) throw new Error(label + ' must match an allowed value.');
  const type = schema.type;
  if (type && !Array.isArray(type)) {
    const valid = type === 'object' ? value && typeof value === 'object' && !Array.isArray(value) : type === 'array' ? Array.isArray(value) : type === 'integer' ? Number.isSafeInteger(value) : type === 'null' ? value === null : typeof value === type;
    if (!valid) throw new Error(label + ' must be ' + type + '.');
  }
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    for (const key of schema.required || []) if (!(key in value)) throw new Error(label + '.' + key + ' is required.');
    for (const [key, item] of Object.entries(value)) { if (schema.additionalProperties === false && !schema.properties?.[key]) throw new Error('Unknown tool argument: ' + key); if (schema.properties?.[key]) validateArguments(schema.properties[key], item, label + '.' + key, depth + 1); }
  }
  if (Array.isArray(value) && schema.items) for (let i = 0; i < value.length; i++) validateArguments(schema.items, value[i], label + '[' + i + ']', depth + 1);
}
function mirrorHeaders(schema, args, headers, depth = 0) {
  if (depth > 10) throw new Error('Tool schema is nested too deeply.');
  for (const [key, property] of Object.entries(schema?.properties || {})) {
    const name = property['x-mcp-header'];
    if (name) { if (!/^[!#$%&'*+.^_`|~0-9A-Za-z-]+$/.test(name)) throw new Error('Invalid MCP parameter header.'); if (args?.[key] !== undefined) headers['Mcp-Param-' + name] = headerValue(args[key]); }
    if (property.properties) mirrorHeaders(property, args?.[key], headers, depth + 1);
  }
}
class Integrations {
  constructor({ userDataDir, fetchImpl = globalThis.fetch, timeoutMs = 30000 } = {}) {
    if (!userDataDir) throw new Error('A user data directory is required.');
    this.file = path.join(userDataDir, 'connections.json'); this.fetch = fetchImpl; this.timeoutMs = timeoutMs;
    this.connections = []; this.sessions = new Map(); this.cache = new Map(); this.status = new Map(); this.sequence = 0;
    try { const data = JSON.parse(fs.readFileSync(this.file, 'utf8')); if (Array.isArray(data)) this.connections = data; } catch {}
  }
  persist() { fs.mkdirSync(path.dirname(this.file), { recursive: true }); fs.writeFileSync(this.file, JSON.stringify(this.connections, null, 2), { mode: 0o600 }); }
  list() { return this.connections.map(({ token, ...value }) => ({ ...value, hasToken: Boolean(token), ...(this.status.get(value.id) || { state: 'disconnected', message: 'Connect to load tools' }), toolCount: this.cache.get(value.id)?.length || 0 })); }
  entry(id) { const value = this.connections.find((c) => c.id === id); if (!value) throw new Error('Connection not found.'); if (!value.enabled) throw new Error('This connection is disabled.'); return value; }
  save(input) {
    const id = input.id || randomUUID(), previous = this.connections.find((c) => c.id === id);
    const name = String(input.name || previous?.name || '').trim(); if (!name) throw new Error('Name this connection.');
    const value = { id, name: name.slice(0, 80), url: endpoint(input.url || previous?.url), enabled: input.enabled ?? previous?.enabled ?? true, token: input.token === undefined ? previous?.token || '' : String(input.token).trim() };
    if (value.token && !/^[\x21-\x7e]+$/.test(value.token)) throw new Error('Paste only the bearer token, without spaces.');
    this.connections = [...this.connections.filter((c) => c.id !== id), value]; this.sessions.delete(id); this.cache.delete(id); this.status.delete(id); this.persist();
    return this.list().find((c) => c.id === id);
  }
  remove(id) { this.connections = this.connections.filter((c) => c.id !== id); this.sessions.delete(id); this.cache.delete(id); this.status.delete(id); this.persist(); return true; }
  async response(response, requestId, signal) {
    if (response.status === 202 || response.status === 204) return {};
    let message;
    if (/text\/event-stream/i.test(response.headers.get('content-type') || '')) {
      const reader = response.body.getReader(), decoder = new TextDecoder(); let buffer = '', size = 0;
      try {
        while (true) {
          if (signal.aborted) throw signal.reason;
          const { done, value } = await reader.read(); if (done) break;
          size += value.byteLength; if (size > 4 * 1024 * 1024) throw new Error('MCP response exceeds 4 MB.');
          buffer += decoder.decode(value, { stream: true }); buffer = buffer.replace(/\r\n/g, '\n');
          let split;
          while ((split = buffer.indexOf('\n\n')) >= 0) {
            const frame = buffer.slice(0, split); buffer = buffer.slice(split + 2);
            const data = frame.split('\n').filter((line) => line.startsWith('data:')).map((line) => line.slice(5).trimStart()).join('\n');
            if (!data) continue;
            let event; try { event = JSON.parse(data); } catch { continue; }
            if (event.id === requestId) { message = event; return this.result(message, response.status); }
          }
        }
      } finally { await reader.cancel().catch(() => {}); }
      throw new Error('MCP stream ended without a matching result.');
    }
    const text = await response.text(); if (text.length > 4 * 1024 * 1024) throw new Error('MCP response exceeds 4 MB.');
    try { message = JSON.parse(text); } catch { throw Object.assign(new Error('MCP returned a non-JSON response (HTTP ' + response.status + ').'), { status: response.status }); }
    return this.result(message, response.status);
  }
  result(message, status) {
    if (status === 401 || status === 403) throw Object.assign(new Error('This MCP connection needs authorization. Add its bearer token or finish authorization with the service.'), { status });
    if (message.error) throw Object.assign(new Error(message.error.message || 'MCP request failed.'), { code: message.error.code, status, data: message.error.data });
    if (status >= 400) throw Object.assign(new Error('MCP request failed (HTTP ' + status + ').'), { status });
    const result = message.result || {};
    if (result.resultType === 'input_required') throw new Error('This MCP tool requires interactive authorization or input. Finish it in the connected service, then retry.');
    return result;
  }
  async rpc(connection, method, params = {}, { signal, notify = false, era, schema } = {}) {
    const session = this.sessions.get(connection.id), version = era === 'modern' || session?.era === 'modern' ? MODERN : LEGACY;
    const modern = version === MODERN;
    const id = notify ? undefined : ++this.sequence;
    const headers = { 'Content-Type': 'application/json', Accept: 'application/json, text/event-stream', 'MCP-Protocol-Version': version, 'Mcp-Method': method };
    if (connection.token) headers.Authorization = 'Bearer ' + connection.token;
    if (session?.sessionId && !modern) headers['Mcp-Session-Id'] = session.sessionId;
    if (params.name) headers['Mcp-Name'] = headerValue(params.name);
    if (schema) mirrorHeaders(schema, params.arguments, headers);
    const body = { jsonrpc: '2.0', ...(id !== undefined ? { id } : {}), method, params: { ...params, ...(modern ? { _meta: { 'io.modelcontextprotocol/protocolVersion': version, 'io.modelcontextprotocol/clientInfo': clientInfo, 'io.modelcontextprotocol/clientCapabilities': {} } } : {}) } };
    const timeout = AbortSignal.timeout(this.timeoutMs), combined = signal ? AbortSignal.any([signal, timeout]) : timeout;
    let response; try { response = await this.fetch(connection.url, { method: 'POST', headers, body: JSON.stringify(body), signal: combined, redirect: 'error' }); } catch (err) { throw new Error(combined.aborted ? 'MCP request cancelled or timed out.' : 'Could not reach this MCP endpoint: ' + err.message); }
    const sessionId = response.headers.get('mcp-session-id'); if (sessionId && !modern) this.sessions.set(connection.id, { era: 'legacy', sessionId });
    return this.response(response, id, combined);
  }
  async connect(id, options = {}) {
    const connection = this.entry(id); this.status.set(id, { state: 'connecting', message: 'Loading connected tools' });
    try {
      try { await this.rpc(connection, 'server/discover', {}, { ...options, era: 'modern' }); this.sessions.set(id, { era: 'modern' }); }
      catch (error) {
        if (error.status === 401 || error.status === 403 || error.code === -32022) throw error;
        if (![400, 404, 405, 406, 415].includes(error.status) && error.code !== -32601 && error.code !== -32600) throw error;
        this.sessions.set(id, { era: 'legacy' });
        const init = await this.rpc(connection, 'initialize', { protocolVersion: LEGACY, capabilities: {}, clientInfo }, options);
        if (init.protocolVersion && ![LEGACY, '2025-06-18', '2025-03-26'].includes(init.protocolVersion)) throw new Error('The server selected an unsupported MCP protocol version.');
        await this.rpc(connection, 'notifications/initialized', {}, { ...options, notify: true });
      }
      const tools = []; let cursor;
      for (let page = 0; page < 20; page++) { const result = await this.rpc(connection, 'tools/list', cursor ? { cursor } : {}, options); for (const tool of result.tools || []) if (tool && typeof tool.name === 'string') tools.push({ name: tool.name, description: String(tool.description || '').slice(0, 1800), inputSchema: tool.inputSchema || { type: 'object' }, annotations: tool.annotations || {} }); if (!result.nextCursor) break; cursor = result.nextCursor; }
      this.cache.set(id, tools.slice(0, 500)); this.status.set(id, { state: 'connected', message: tools.length + ' tools available', era: this.sessions.get(id)?.era });
      return this.list().find((c) => c.id === id);
    } catch (error) { this.status.set(id, { state: 'error', message: error.message }); throw error; }
  }
  async tools(id, options = {}) { if (!this.cache.has(id)) await this.connect(id, options); return this.cache.get(id).map((tool) => ({ ...tool, connectionId: id })); }
  async call(id, name, args = {}, options = {}) {
    const connection = this.entry(id), tools = await this.tools(id, options), tool = tools.find((t) => t.name === name);
    if (!tool) throw new Error('That tool is not advertised by this connection.');
    validateArguments(tool.inputSchema, args);
    const result = await this.rpc(connection, 'tools/call', { name, arguments: args }, { ...options, schema: tool.inputSchema });
    if (result.isError) throw new Error((result.content || []).filter((c) => c.type === 'text').map((c) => c.text).join('\n') || 'The connected tool reported an error.');
    return result;
  }
  prompt() { const entries = this.connections.filter((c) => c.enabled).flatMap((c) => (this.cache.get(c.id) || []).map((t) => ({ connectionId: c.id, connection: c.name, name: t.name, description: t.description, inputSchema: t.inputSchema }))); return entries.length ? '\nConnected MCP tools (call via pip-pc {tool:"mcp",connectionId,name,arguments}):\n' + JSON.stringify(entries).slice(0, 18000) : ''; }
  async close() { for (const connection of this.connections) { const session = this.sessions.get(connection.id); if (!session?.sessionId) continue; const headers = { 'Mcp-Session-Id': session.sessionId, 'MCP-Protocol-Version': LEGACY }; if (connection.token) headers.Authorization = 'Bearer ' + connection.token; try { await this.fetch(connection.url, { method: 'DELETE', headers, signal: AbortSignal.timeout(1500), redirect: 'error' }); } catch {} } this.sessions.clear(); }
}
module.exports = { Integrations, validateArguments, endpoint, MODERN, LEGACY };
