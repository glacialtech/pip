(function () {
  'use strict';
  const el = (id) => document.getElementById(id), api = window.pip;
  function slot(kind) {
    const value = { baseUrl: el(kind + '_base').value.trim(), model: el(kind + '_model').value.trim() };
    const key = el(kind + '_key').value.trim(); if (key) value.apiKey = key;
    return value;
  }
  function choices(rows, input, listId, chipsId) {
    const list = el(listId); list.replaceChildren(); const chips = chipsId && el(chipsId); chips?.replaceChildren();
    for (const row of rows) {
      const label = [row.label !== row.id ? row.label : '', row.language, row.gender].filter(Boolean).join(' · ');
      const option = document.createElement('option'); option.value = row.id; option.label = label || row.id; list.append(option);
      if (chips) {
        const button = document.createElement('button'); button.type = 'button'; button.className = 'chip'; button.textContent = row.id;
        button.title = label || row.id; button.setAttribute('aria-pressed', String(input.value === row.id)); button.classList.toggle('on', input.value === row.id);
        button.onclick = () => { input.value = row.id; input.dispatchEvent(new Event('input', { bubbles: true })); for (const item of chips.children) { item.classList.toggle('on', item === button); item.setAttribute('aria-pressed', String(item === button)); } };
        chips.append(button);
      }
    }
  }
  function bind(buttonId, kind, isVoice, listId, chipsId, statusId) {
    const button = el(buttonId); if (!button) return;
    button.onclick = async () => {
      const status = el(statusId); button.disabled = true; button.textContent = 'Fetching…'; status.textContent = 'Fetching the available choices…';
      try {
        const rows = isVoice ? await api.listSpeechVoices(slot(kind)) : await api.listSpeechModels(kind, slot(kind));
        choices(rows, el(isVoice ? 'tts_voice' : kind + '_model'), listId, chipsId);
        status.textContent = rows.length ? `Found ${rows.length} ${isVoice ? 'voices' : 'models'}. Pick one, then Save${isVoice ? ' and play a sample.' : '. The selected model downloads on first use.'}` : `This endpoint returned no ${isVoice ? 'voices' : 'models'}. Check the endpoint URL and API key, or type a ${isVoice ? 'voice' : 'model'} name.`;
      } catch (error) { status.textContent = error.message || String(error); }
      finally { button.disabled = false; button.textContent = 'Fetch'; }
    };
  }
  bind('fetchWhisperModels', 'stt', false, 'whisperModels', 'whisperChoices', 'whisperCatalogueStatus');
  bind('fetchSpeechModels', 'tts', false, 'speechModels', null, 'voiceCatalogueStatus');
  bind('fetchVoices', 'tts', true, 'speechVoices', 'voiceChoices', 'voiceCatalogueStatus');
})();
