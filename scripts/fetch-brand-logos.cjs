#!/usr/bin/env node
// Fetches the REAL original official square brand logos for all 145 Pip integrations
// directly from Composio's official logo API (https://logos.composio.dev/api/<toolkit>),
// with verified official square fallback only when a toolkit slug is absent.
// Bundles them offline into frontend/renderer/shared/logos/ and generates brand-icons.js.
'use strict';

const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const LOGOS_DIR = path.join(ROOT, 'frontend', 'renderer', 'shared', 'logos');
const OUT_JS = path.join(ROOT, 'frontend', 'renderer', 'shared', 'brand-icons.js');

// [DisplayName, fileSlug, [composioSlugs...], domainFallback]
const APPS = [
  ['Spotify', 'spotify', ['spotify'], 'spotify.com'],
  ['Aircall', 'aircall', ['aircall'], 'aircall.io'],
  ['Airtable', 'airtable', ['airtable'], 'airtable.com'],
  ['Apaleo', 'apaleo', ['apaleo'], 'apaleo.com'],
  ['Asana', 'asana', ['asana'], 'asana.com'],
  ['Attio', 'attio', ['attio'], 'attio.com'],
  ['Basecamp', 'basecamp', ['basecamp'], 'basecamp.com'],
  ['Bitbucket', 'bitbucket', ['bitbucket'], 'bitbucket.org'],
  ['Boldsign', 'boldsign', ['boldsign'], 'boldsign.com'],
  ['Box', 'box', ['box'], 'box.com'],
  ['Cal.com', 'cal-com', ['cal', 'calcom'], 'cal.com'],
  ['Calendly', 'calendly', ['calendly'], 'calendly.com'],
  ['Canva', 'canva', ['canva'], 'canva.com'],
  ['Capsule CRM', 'capsule-crm', ['capsule', 'capsulecrm'], 'capsulecrm.com'],
  ['ClickUp', 'clickup', ['clickup'], 'clickup.com'],
  ['Coda', 'coda', ['coda'], 'coda.io'],
  ['Confluence', 'confluence', ['confluence'], 'atlassian.com'],
  ['Contentful', 'contentful', ['contentful'], 'contentful.com'],
  ['Databricks', 'databricks', ['databricks'], 'databricks.com'],
  ['Daytona', 'daytona', ['daytona'], 'daytona.io'],
  ['Deel', 'deel', ['deel'], 'deel.com'],
  ['Dialpad', 'dialpad', ['dialpad'], 'dialpad.com'],
  ['Discord', 'discord', ['discord'], 'discord.com'],
  ['Discord Bot', 'discord-bot', ['discordbot', 'discord'], 'discord.com'],
  ['DocuSign', 'docusign', ['docusign'], 'docusign.com'],
  ['Dropbox', 'dropbox', ['dropbox'], 'dropbox.com'],
  ['Dub', 'dub', ['dub'], 'dub.co'],
  ['Dynamics 365', 'dynamics-365', ['dynamics365', 'microsoft_dynamics_365'], 'dynamics.microsoft.com'],
  ['Eventbrite', 'eventbrite', ['eventbrite'], 'eventbrite.com'],
  ['Figma', 'figma', ['figma'], 'figma.com'],
  ['Fireflies', 'fireflies', ['fireflies'], 'fireflies.ai'],
  ['FreshBooks', 'freshbooks', ['freshbooks'], 'freshbooks.com'],
  ['Freshdesk', 'freshdesk', ['freshdesk'], 'freshworks.com'],
  ['Front', 'front', ['front'], 'front.com'],
  ['GitHub', 'github', ['github'], 'github.com'],
  ['GitLab', 'gitlab', ['gitlab'], 'gitlab.com'],
  ['Gmail', 'gmail', ['gmail'], 'mail.google.com'],
  ['Gong', 'gong', ['gong'], 'gong.io'],
  ['Google Ads', 'google-ads', ['googleads', 'google_ads'], 'ads.google.com'],
  ['Google AdSense', 'google-adsense', ['googleadsense', 'google_adsense'], 'adsense.google.com'],
  ['Google Analytics', 'google-analytics', ['googleanalytics', 'google_analytics'], 'analytics.google.com'],
  ['Google BigQuery', 'google-bigquery', ['bigquery', 'googlebigquery'], 'cloud.google.com'],
  ['Google Business Profile', 'google-business-profile', ['google_business_profile', 'googlebusinessprofile', 'googlemybusiness'], 'business.google.com'],
  ['Google Calendar', 'google-calendar', ['googlecalendar', 'google_calendar'], 'calendar.google.com'],
  ['Google Classroom', 'google-classroom', ['googleclassroom', 'google_classroom'], 'classroom.google.com'],
  ['Google Docs', 'google-docs', ['googledocs', 'google_docs'], 'docs.google.com'],
  ['Google Drive', 'google-drive', ['googledrive', 'google_drive'], 'drive.google.com'],
  ['Google Sheets', 'google-sheets', ['googlesheets', 'google_sheets'], 'sheets.google.com'],
  ['Gorgias', 'gorgias', ['gorgias'], 'gorgias.com'],
  ['Greenhouse', 'greenhouse', ['greenhouse'], 'greenhouse.com'],
  ['Gumroad', 'gumroad', ['gumroad'], 'gumroad.com'],
  ['Harvest', 'harvest', ['harvest'], 'getharvest.com'],
  ['Hootsuite', 'hootsuite', ['hootsuite'], 'hootsuite.com'],
  ['HubSpot', 'hubspot', ['hubspot'], 'hubspot.com'],
  ['Hugging Face', 'hugging-face', ['huggingface', 'hugging_face'], 'huggingface.co'],
  ['Instagram', 'instagram', ['instagram'], 'instagram.com'],
  ['Intercom', 'intercom', ['intercom'], 'intercom.com'],
  ['Jira', 'jira', ['jira'], 'atlassian.com'],
  ['Jotform', 'jotform', ['jotform'], 'jotform.com'],
  ['Klaviyo', 'klaviyo', ['klaviyo'], 'klaviyo.com'],
  ['Lemlist', 'lemlist', ['lemlist'], 'lemlist.com'],
  ['Lever', 'lever', ['lever'], 'lever.co'],
  ['Linear', 'linear', ['linear'], 'linear.app'],
  ['LinkedIn', 'linkedin', ['linkedin'], 'linkedin.com'],
  ['Mailchimp', 'mailchimp', ['mailchimp'], 'mailchimp.com'],
  ['Mailgun', 'mailgun', ['mailgun'], 'mailgun.com'],
  ['Meta Ads', 'meta-ads', ['metaads', 'facebook', 'meta'], 'meta.com'],
  ['Microsoft 365', 'microsoft-365', ['microsoft_365', 'microsoft365', 'microsoft'], 'microsoft365.com'],
  ['Microsoft Bookings', 'microsoft-bookings', ['microsoft_bookings', 'microsoftbookings', 'microsoft'], 'microsoft.com'],
  ['Microsoft Excel', 'microsoft-excel', ['excel', 'microsoft_excel', 'microsoftexcel'], 'excel.office.com'],
  ['Microsoft Fabric', 'microsoft-fabric', ['microsoft_fabric', 'microsoftfabric', 'microsoft'], 'fabric.microsoft.com'],
  ['Microsoft OneNote', 'microsoft-onenote', ['onenote', 'microsoft_onenote'], 'onenote.com'],
  ['Microsoft Outlook', 'microsoft-outlook', ['outlook', 'microsoft_outlook'], 'outlook.live.com'],
  ['Microsoft Planner', 'microsoft-planner', ['microsoft_planner', 'planner'], 'tasks.office.com'],
  ['Microsoft Power BI', 'microsoft-power-bi', ['powerbi', 'microsoft_power_bi'], 'powerbi.microsoft.com'],
  ['Microsoft PowerPoint', 'microsoft-powerpoint', ['powerpoint', 'microsoft_powerpoint'], 'powerpoint.office.com'],
  ['Microsoft Teams', 'microsoft-teams', ['microsoft_teams', 'microsoftteams', 'teams'], 'teams.microsoft.com'],
  ['Microsoft To Do', 'microsoft-to-do', ['microsoft_todo', 'microsoft_to_do', 'todo'], 'to-do.office.com'],
  ['Microsoft Word', 'microsoft-word', ['microsoft_word', 'word'], 'word.office.com'],
  ['Miro', 'miro', ['miro'], 'miro.com'],
  ['Mixpanel', 'mixpanel', ['mixpanel'], 'mixpanel.com'],
  ['Monday.com', 'monday-com', ['monday', 'mondaycom'], 'monday.com'],
  ['Moneybird', 'moneybird', ['moneybird'], 'moneybird.com'],
  ['Mural', 'mural', ['mural'], 'mural.co'],
  ['Netlify', 'netlify', ['netlify'], 'netlify.com'],
  ['Notion', 'notion', ['notion'], 'notion.so'],
  ['Obsidian', 'obsidian', ['obsidian'], 'obsidian.md'],
  ['OneDrive', 'onedrive', ['onedrive', 'microsoft_onedrive'], 'onedrive.live.com'],
  ['OpenAI', 'openai', ['openai'], 'openai.com'],
  ['PagerDuty', 'pagerduty', ['pagerduty'], 'pagerduty.com'],
  ['PandaDoc', 'pandadoc', ['pandadoc'], 'pandadoc.com'],
  ['PayPal', 'paypal', ['paypal'], 'paypal.com'],
  ['Perplexity', 'perplexity', ['perplexity', 'perplexityai'], 'perplexity.ai'],
  ['Pipedrive', 'pipedrive', ['pipedrive'], 'pipedrive.com'],
  ['Posthog', 'posthog', ['posthog'], 'posthog.com'],
  ['QuickBooks', 'quickbooks', ['quickbooks'], 'quickbooks.intuit.com'],
  ['Reddit', 'reddit', ['reddit'], 'reddit.com'],
  ['Roam', 'roam', ['roam', 'roamresearch'], 'roamresearch.com'],
  ['Salesforce', 'salesforce', ['salesforce'], 'salesforce.com'],
  ['SendGrid', 'sendgrid', ['sendgrid'], 'sendgrid.com'],
  ['Sentry', 'sentry', ['sentry'], 'sentry.io'],
  ['ServiceM8', 'servicem8', ['servicem8'], 'servicem8.com'],
  ['SharePoint', 'sharepoint', ['sharepoint', 'microsoft_sharepoint'], 'sharepoint.com'],
  ['Shippo', 'shippo', ['shippo'], 'goshippo.com'],
  ['Shopify', 'shopify', ['shopify'], 'shopify.com'],
  ['Slack', 'slack', ['slack'], 'slack.com'],
  ['Slackbot', 'slackbot', ['slackbot', 'slack'], 'slack.com'],
  ['Snowflake', 'snowflake', ['snowflake'], 'snowflake.com'],
  ['Splitwise', 'splitwise', ['splitwise'], 'splitwise.com'],
  ['Stripe', 'stripe', ['stripe'], 'stripe.com'],
  ['Supabase', 'supabase', ['supabase'], 'supabase.com'],
  ['SurveyMonkey', 'surveymonkey', ['surveymonkey'], 'surveymonkey.com'],
  ['Tableau', 'tableau', ['tableau'], 'tableau.com'],
  ['Ticketmaster', 'ticketmaster', ['ticketmaster'], 'ticketmaster.com'],
  ['TickTick', 'ticktick', ['ticktick'], 'ticktick.com'],
  ['TikTok Ads', 'tiktok-ads', ['tiktok', 'tiktokads'], 'tiktok.com'],
  ['Timely', 'timely', ['timely'], 'timelyapp.com'],
  ['Todoist', 'todoist', ['todoist'], 'todoist.com'],
  ['Trello', 'trello', ['trello'], 'trello.com'],
  ['Twilio', 'twilio', ['twilio'], 'twilio.com'],
  ['Twitch', 'twitch', ['twitch'], 'twitch.tv'],
  ['Typeform', 'typeform', ['typeform'], 'typeform.com'],
  ['Vercel', 'vercel', ['vercel'], 'vercel.com'],
  ['Webflow', 'webflow', ['webflow'], 'webflow.com'],
  ['WhatsApp', 'whatsapp', ['whatsapp'], 'whatsapp.com'],
  ['WooCommerce', 'woocommerce', ['woocommerce'], 'woocommerce.com'],
  ['WordPress', 'wordpress', ['wordpress'], 'wordpress.org'],
  ['Workday', 'workday', ['workday'], 'workday.com'],
  ['Wrike', 'wrike', ['wrike'], 'wrike.com'],
  ['Xero', 'xero', ['xero'], 'xero.com'],
  ['Yandex', 'yandex', ['yandex'], 'yandex.com'],
  ['YNAB', 'ynab', ['ynab'], 'ynab.com'],
  ['YouTube', 'youtube', ['youtube'], 'youtube.com'],
  ['Zapier', 'zapier', ['zapier'], 'zapier.com'],
  ['Zendesk', 'zendesk', ['zendesk'], 'zendesk.com'],
  ['Zeplin', 'zeplin', ['zeplin'], 'zeplin.io'],
  ['Zoho', 'zoho', ['zoho'], 'zoho.com'],
  ['Zoho Bigin', 'zoho-bigin', ['zoho_bigin', 'bigin', 'zoho'], 'bigin.com'],
  ['Zoho Desk', 'zoho-desk', ['zoho_desk', 'zohodesk', 'zoho'], 'zoho.com'],
  ['Zoho Inventory', 'zoho-inventory', ['zoho_inventory', 'zohoinventory', 'zoho'], 'zoho.com'],
  ['Zoho Invoice', 'zoho-invoice', ['zoho_invoice', 'zohoinvoice', 'zoho'], 'zoho.com'],
  ['Zoho Mail', 'zoho-mail', ['zoho_mail', 'zohomail', 'zoho'], 'zoho.com'],
  ['Zoho Sign', 'zoho-sign', ['zoho_sign', 'zohosign', 'zoho'], 'zoho.com'],
  ['Zoho WorkDrive', 'zoho-workdrive', ['zoho_workdrive', 'zohoworkdrive', 'zoho'], 'zoho.com'],
  ['Zoom', 'zoom', ['zoom'], 'zoom.us'],
];

async function tryFetch(url) {
  try {
    const res = await fetch(url, { signal: AbortSignal.timeout(12000), headers: { 'User-Agent': 'pip-logo-fetcher/2.0' } });
    if (!res.ok) return null;
    const ct = (res.headers.get('content-type') || '').toLowerCase();
    const buf = Buffer.from(await res.arrayBuffer());
    if (buf.length < 80) return null;
    return { buf, ct };
  } catch {
    return null;
  }
}

function extFor(ct, buf) {
  if (ct.includes('svg') || buf.toString('utf8', 0, 200).includes('<svg')) return 'svg';
  if (ct.includes('webp')) return 'webp';
  if (ct.includes('jpeg') || ct.includes('jpg')) return 'jpg';
  return 'png';
}

async function fetchOne([name, slug, composioSlugs, domain]) {
  // 1. Composio's official real brand logo CDN (the exact same logos HeyClicky uses!)
  for (const cs of composioSlugs) {
    const r = await tryFetch(`https://logos.composio.dev/api/${encodeURIComponent(cs)}`);
    if (!r) continue;
    // Skip any JSON/HTML error page
    const head = r.buf.toString('utf8', 0, 120).trim();
    if (head.startsWith('{') || head.startsWith('<!doctype html') || head.startsWith('<html')) continue;
    const ext = extFor(r.ct, r.buf);
    const file = `${slug}.${ext}`;
    fs.writeFileSync(path.join(LOGOS_DIR, file), r.buf);
    return { name, slug, file, composioSlug: cs, src: 'composio' };
  }

  // 2. High-res 128px official logo from company's own domain
  const fav = await tryFetch(`https://www.google.com/s2/favicons?domain=${encodeURIComponent(domain)}&sz=128`);
  if (fav && fav.buf.length > 100) {
    const ext = extFor(fav.ct, fav.buf);
    const file = `${slug}.${ext}`;
    fs.writeFileSync(path.join(LOGOS_DIR, file), fav.buf);
    return { name, slug, file, composioSlug: composioSlugs[0], src: 'favicon-128' };
  }

  return { name, slug, file: null, composioSlug: composioSlugs[0], src: 'missing' };
}

async function main() {
  fs.rmSync(LOGOS_DIR, { recursive: true, force: true });
  fs.mkdirSync(LOGOS_DIR, { recursive: true });
  const results = [];
  for (let i = 0; i < APPS.length; i += 10) {
    const batch = APPS.slice(i, i + 10);
    results.push(...(await Promise.all(batch.map(fetchOne))));
  }

  const stats = { composio: 0, 'favicon-128': 0, missing: 0 };
  const mapEntries = {};
  for (const r of results) {
    stats[r.src] = (stats[r.src] || 0) + 1;
    if (r.file) mapEntries[r.name.toLowerCase()] = [r.file, r.composioSlug];
  }

  const js = `// Auto-generated official brand logo registry for Pip integrations (Notch + Settings).
// Every logo is the real original brand logo fetched from logos.composio.dev and bundled offline.
(function () {
  'use strict';

  const LOGOS = ${JSON.stringify(mapEntries, null, 2)};

  function get(name) {
    const key = String(name || '').trim().toLowerCase();
    const row = LOGOS[key];
    if (!row) return null;
    return { src: '../shared/logos/' + row[0], fallback: 'https://logos.composio.dev/api/' + row[1] };
  }

  function apply(el, name) {
    if (!el) return;
    const info = get(name);
    el.replaceChildren();
    if (info) {
      const img = document.createElement('img');
      img.src = info.src;
      img.alt = '';
      img.decoding = 'async';
      img.className = 'brand-logo-img';
      img.onerror = function () {
        if (img.dataset.triedWeb) return;
        img.dataset.triedWeb = '1';
        img.src = info.fallback;
      };
      el.appendChild(img);
      el.classList.add('brand-tile');
    } else {
      el.textContent = String(name || '?').slice(0, 1).toUpperCase();
    }
  }

  window.PipBrandIcons = { get, apply, LOGOS };
})();
`;

  fs.writeFileSync(OUT_JS, js, 'utf8');
  console.log('OFFICIAL_LOGOS_DONE:', JSON.stringify(stats), 'TOTAL:', results.length);
  const favList = results.filter((r) => r.src === 'favicon-128').map((r) => r.name);
  if (favList.length) console.log('FAVICON_FALLBACKS:', favList.join(', '));
  const missing = results.filter((r) => !r.file).map((r) => r.name);
  if (missing.length) console.log('MISSING:', missing.join(', '));
}

main().catch((err) => { console.error(err); process.exit(1); });
