'use strict';
require('dotenv').config();
const { serve } = require('@hono/node-server');
const { config, warnings } = require('./config');
const { createApp } = require('./app');

const { app, store } = createApp(config);
for (const w of warnings()) console.warn('[pipcloud] ' + w);

const server = serve({ fetch: app.fetch, port: config.port }, (info) => {
  console.log(`[pipcloud] listening on http://127.0.0.1:${info.port}  (billing: ${config.bypassBilling ? 'BYPASS — dev only' : 'stripe'})`);
});

const shutdown = () => { try { store.flush(); } catch {} try { server.close?.(); } catch {} process.exit(0); };
process.on('SIGINT', shutdown);
process.on('SIGTERM', shutdown);
