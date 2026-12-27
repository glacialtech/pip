// Crisp inline SVG marks for AI model providers (used in Settings, Usage, and the chat model picker).
(function () {
  'use strict';

  const SVGS = {
    local: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M8.4 3.2c-.8 0-1.4.7-1.4 1.6v3.7c-1.3.9-2.2 2.4-2.2 4.2 0 1.4.5 2.7 1.4 3.7v2.4c0 1.1.9 2 2 2h7.6c1.1 0 2-.9 2-2v-2.4c.9-1 1.4-2.3 1.4-3.7 0-1.8-.9-3.3-2.2-4.2V4.8c0-.9-.6-1.6-1.4-1.6s-1.5.7-1.7 1.6l-.4 1.9c-.5-.1-1-.2-1.5-.2s-1 .1-1.5.2l-.4-1.9c-.2-.9-.9-1.6-1.7-1.6zm1.1 8.6a1.1 1.1 0 1 1 0 2.2 1.1 1.1 0 0 1 0-2.2zm5 0a1.1 1.1 0 1 1 0 2.2 1.1 1.1 0 0 1 0-2.2zm-4.1 3.7h3.2c.3 0 .5.3.4.6-.3.9-1.1 1.4-2 1.4s-1.7-.5-2-1.4c-.1-.3.1-.6.4-.6z"/></svg>',
    anthropic: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 2.2l1.2 6.3 5.2-3.9-3.9 5.2 6.3 1.2-6.3 1.2 3.9 5.2-5.2-3.9-1.2 6.3-1.2-6.3-5.2 3.9 3.9-5.2-6.3-1.2 6.3-1.2-3.9-5.2 5.2 3.9z"/></svg>',
    openai: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M20.2 9.9a4.9 4.9 0 0 0-.4-4 5 5 0 0 0-5.4-2.4A4.9 4.9 0 0 0 10.7 2a5 5 0 0 0-4.8 3.5 4.9 4.9 0 0 0-3.3 2.4 5 5 0 0 0 .6 5.9 4.9 4.9 0 0 0 .4 4 5 5 0 0 0 5.4 2.4A4.9 4.9 0 0 0 12.7 22a5 5 0 0 0 4.8-3.5 4.9 4.9 0 0 0 3.3-2.4 5 5 0 0 0-.6-6.2zM12.7 20.5a3.5 3.5 0 0 1-2.3-.8l.1-.1 3.8-2.2c.2-.1.3-.3.3-.5v-5.3l1.6.9v4.6a3.5 3.5 0 0 1-3.5 3.4zM5.1 17.2a3.5 3.5 0 0 1-.4-2.4l.1.1 3.8 2.2c.2.1.4.1.6 0l4.6-2.7v1.8l-3.9 2.2a3.5 3.5 0 0 1-4.8-1.2zM4.1 8.8a3.5 3.5 0 0 1 1.8-1.5v4.5c0 .2.1.4.3.5l4.6 2.7-1.6.9-3.9-2.2a3.5 3.5 0 0 1-1.2-4.9zm13.1 3.1-4.6-2.7 1.6-.9 3.9 2.2a3.5 3.5 0 0 1-.5 6.3v-4.5c0-.2-.2-.4-.4-.4zm1.6-2.4-.1-.1-3.8-2.2a.6.6 0 0 0-.6 0L9.7 9.9V8.1l3.9-2.2a3.5 3.5 0 0 1 5.2 3.6zm-10 3.3-1.6-.9V7.3a3.5 3.5 0 0 1 5.8-2.7l-.1.1-3.8 2.2c-.2.1-.3.3-.3.5v5.4zm.9-1.9 2.1-1.2 2.1 1.2v2.4l-2.1 1.2-2.1-1.2v-2.4z"/></svg>',
    deepseek: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M19.8 11.4c-.6-3.3-3.5-5.6-7.1-5.6-2.5 0-4.7 1.1-6.1 2.9-.8-.6-1.9-.9-3-.7-.4.1-.6.5-.4.9.5 1 .9 2 .8 3.2-.2 3.5 2.5 6.4 6.5 6.4 4.5 0 8.5-2.6 9.6-6.2.1-.4.1-.7-.3-.9zM14.7 12a1.1 1.1 0 1 1 0-2.2 1.1 1.1 0 0 1 0 2.2z"/></svg>',
    kimi: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M14.2 3.4a8.6 8.6 0 1 0 6.4 14.3 7 7 0 0 1-8.8-9.2 7 7 0 0 1 2.4-5.1z"/><circle cx="17.5" cy="7" r="1.6"/></svg>',
    gemini: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 2c.7 5.2 4.8 9.3 10 10-5.2.7-9.3 4.8-10 10-.7-5.2-4.8-9.3-10-10 5.2-.7 9.3-4.8 10-10z"/></svg>',
    xai: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M17.6 3.5h3L13.7 11l7.3 9.5h-5.4l-4.5-6-5.2 6H2.9l7.2-8.2L3.2 3.5h5.5l4.1 5.4 4.8-5.4zm-1 15.2h1.6L7.6 5.2H5.9l10.7 13.5z"/></svg>',
    qwen: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 2.5l8.2 4.7v9.5L12 21.5l-8.2-4.8V7.2L12 2.5zm0 2.7L6.2 8.6v6.8L12 18.8l5.8-3.4V8.6L12 5.2zm0 2.6l3.6 2.1v4.2L12 16.2l-3.6-2.1V9.9L12 7.8z"/></svg>',
    mistral: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M3 5h3.6v3.5H3V5zm14.4 0H21v3.5h-3.6V5zM3 8.5h7.2V12H3V8.5zm10.8 0H21V12h-7.2V8.5zM3 12h18v3.5H3V12zm0 3.5h3.6V19H3v-3.5zm7.2 0h3.6V19h-3.6v-3.5zm7.2 0H21V19h-3.6v-3.5z"/></svg>',
    groq: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 3a9 9 0 1 0 9 9v-1.2h-8.4v2.8h5.3a6.2 6.2 0 1 1-1.9-5.8l2-2A8.9 8.9 0 0 0 12 3z"/></svg>',
    openrouter: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="5" cy="12" r="2.2"/><circle cx="19" cy="6.5" r="2.2"/><circle cx="19" cy="17.5" r="2.2"/><path d="M7.2 12h3.3c1.6 0 2.3-.9 3-2.5.6-1.5 1.4-3 3.3-3"/><path d="M7.2 12h3.3c1.6 0 2.3.9 3 2.5.6 1.5 1.4 3 3.3 3"/></svg>',
    custom: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 22v-5M9 8V2M15 8V2M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8z"/></svg>',
    dynamic: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 12h5l3-6 3 12 2-6h3"/></svg>'
  };

  const COLORS = {
    local: '#eef0f5',
    anthropic: '#d97757',
    openai: '#eef0f5',
    deepseek: '#5b8cff',
    kimi: '#a78bfa',
    gemini: '#60a5fa',
    xai: '#eef0f5',
    qwen: '#8b7dff',
    mistral: '#ff8a3d',
    groq: '#f55036',
    openrouter: '#4cc38a',
    custom: '#a3a9b8',
    dynamic: '#4c8dff'
  };

  function getSvg(id) {
    const key = String(id || '').trim().toLowerCase();
    return SVGS[key] || SVGS.custom;
  }

  function getColor(id, fallback) {
    const key = String(id || '').trim().toLowerCase();
    return COLORS[key] || fallback || '#a3a9b8';
  }

  function create(id, { size = 16, box = false, color } = {}) {
    const span = document.createElement('span');
    span.className = box ? 'prov-logo-box' : 'prov-logo';
    span.setAttribute('aria-hidden', 'true');
    const c = color || getColor(id);
    span.style.color = c;
    if (!box && size) {
      span.style.width = size + 'px';
      span.style.height = size + 'px';
    }
    span.innerHTML = getSvg(id);
    return span;
  }

  window.PipProviderIcons = { getSvg, getColor, create, SVGS, COLORS };
})();
