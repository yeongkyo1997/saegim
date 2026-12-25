/* 다섯 시안이 함께 쓰는 동작: 명언 받기, 오늘의 명언 보관, 저장, 복사, 공유.
   주소 뒤에 ?demo=saved | empty | error | loading 을 붙이면 저장소를 건드리지 않고 그 상태를 볼 수 있다. */
window.Saegim = (() => {
  const API = 'https://korean-advice-open-api.vercel.app/api/advice';
  const KEY = { today: 'saegim.today', saved: 'saegim.saved' };
  const demo = new URLSearchParams(location.search).get('demo');
  const SAMPLES = [
    { author: '소크라테스', authorProfile: '고대 그리스 철학자', message: '반성되지 않는 삶은 인간으로서 살 가치가 없다.' },
    { author: '정주영', authorProfile: '한국 기업가, 현대그룹 창업자', message: '이봐, 해봤어?' },
    { author: '루이 파스퇴르', authorProfile: '프랑스 생물학자, 화학자', message: '우연은 준비된 마음에게만 미소 짓는다.' },
    { author: '찰리 채플린', authorProfile: '영국 출신 코미디언, 배우, 영화감독', message: '인생은 가까이서 보면 비극, 멀리서 보면 희극이다.' },
    { author: '스티브 잡스', authorProfile: '미국 기업가, 애플 공동 창업자', message: '늘 갈망하고 우직하게 나아가라.' },
    { author: '미겔 데 세르반테스', authorProfile: '스페인 작가, <돈키호테>의 저자', message: '그 사람이 읽은 책과 사귄 친구를 보면 그 사람을 알 수 있다.' },
  ];

  const read = (key, fallback) => { try { return JSON.parse(localStorage.getItem(key)) ?? fallback; } catch { return fallback; } };
  const write = (key, value) => { if (demo) return; try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* 저장이 막힌 브라우저에서는 이 화면에서만 유지한다 */ } };
  const same = (a, b) => Boolean(a && b) && a.author === b.author && a.message === b.message;
  const now = new Date();
  const dayKey = (d = new Date()) => [d.getFullYear(), d.getMonth() + 1, d.getDate()].join('-');
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));

  async function request() {
    if (demo === 'loading') await new Promise(() => {});
    if (demo === 'error') { await wait(300); throw new Error('demo'); }
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), 8000);
    try {
      const res = await fetch(API, { cache: 'no-store', signal: ctrl.signal });
      if (!res.ok) throw new Error('HTTP ' + res.status);
      const q = await res.json();
      if (!q || !q.message || !q.author) throw new Error('empty');
      return { author: q.author, authorProfile: q.authorProfile || '', message: q.message };
    } finally { clearTimeout(timer); }
  }
  async function random(avoid) {
    let q = await request();
    for (let i = 0; i < 2 && avoid.some((a) => same(q, a)); i += 1) q = await request();
    return q;
  }
  let pendingToday = null;
  function today() {
    const kept = demo ? null : read(KEY.today, null);
    if (kept && kept.day === dayKey()) return Promise.resolve(kept.quote);
    pendingToday ??= request()
      .then((quote) => { write(KEY.today, { day: dayKey(), quote }); return quote; })
      .finally(() => { pendingToday = null; });
    return pendingToday;
  }

  /* 자정을 넘긴 뒤 다시 보면 날짜와 오늘의 명언을 새로 받는다. */
  document.addEventListener('visibilitychange', () => { if (!document.hidden && dayKey() !== dayKey(now)) location.reload(); });

  let saved = demo === 'empty' ? [] : demo ? SAMPLES.slice() : read(KEY.saved, []);
  if (!Array.isArray(saved)) saved = [];
  const listeners = new Set();
  const commit = (next) => { saved = next; write(KEY.saved, saved); listeners.forEach((fn) => fn(saved)); };
  const isSaved = (q) => saved.some((s) => same(s, q));
  const toggle = (q) => commit(isSaved(q) ? saved.filter((s) => !same(s, q)) : [q, ...saved]);
  const onSaved = (fn) => { listeners.add(fn); fn(saved); };
  addEventListener('storage', (e) => { if (e.key === KEY.saved && !demo) { saved = read(KEY.saved, []); listeners.forEach((fn) => fn(saved)); } });

  const asText = (q) => q.message + '\n' + q.author;
  async function copy(q) {
    try { await navigator.clipboard.writeText(asText(q)); return true; } catch { /* 아래 방법으로 한 번 더 시도한다 */ }
    const area = document.createElement('textarea');
    area.value = asText(q); area.className = 'visually-hidden';
    document.body.append(area); area.select();
    let ok = false; try { ok = document.execCommand('copy'); } catch { ok = false; }
    area.remove(); return ok;
  }

  const lengthOf = (text) => (text.length <= 16 ? 's' : text.length <= 34 ? 'm' : text.length <= 54 ? 'l' : 'xl');
  const count = (text) => (text.match(/[\p{L}\p{N}]/gu) || []).length;
  const WAITING = '명언을 불러오는 중입니다.';
  const FAILED = '명언을 불러오지 못했습니다.', RETRY = '인터넷 연결을 확인하고 다시 시도해 주세요.';

  /* 명언 한 자리. mode 는 today 또는 random, onPaint 는 시안마다 다른 조판을 맡는다. */
  function card(root, { mode = 'today', onPaint, avoid } = {}) {
    const part = (name) => root.querySelector('[data-' + name + ']');
    const act = (name) => root.querySelectorAll('[data-act="' + name + '"]');
    const status = part('status');
    let quote = null, busy = false, timer = 0, slow = 0, turn = 0;
    part('message').setAttribute('aria-live', 'polite');
    const say = (text, keep) => { clearTimeout(timer); status.textContent = text; if (text && !keep) timer = setTimeout(() => { status.textContent = ''; }, 4000); };
    const syncSave = () => act('save').forEach((b) => {
      const on = isSaved(quote); b.dataset.on = on; b.disabled = !quote; b.textContent = on ? '저장 취소' : '저장하기';
    });
    const paint = (q, how) => {
      quote = q; root.dataset.mode = how; root.dataset.state = 'ready'; root.dataset.len = lengthOf(q.message);
      part('message').textContent = q.message.replace(/%(?=[가-힣])/g, '%' + String.fromCharCode(8288)); /* 퍼센트와 조사가 줄에서 갈라지지 않게 잇는다 */
      part('author').textContent = q.author;
      if (part('profile')) part('profile').textContent = q.authorProfile;
      ['copy', 'share'].forEach((n) => act(n).forEach((b) => { b.disabled = false; }));
      act('today').forEach((b) => (how === 'today' ? b.setAttribute('aria-current', 'true') : b.removeAttribute('aria-current')));
      syncSave(); onPaint?.(q, how);
    };
    const fail = (how) => {
      root.dataset.retry = how;
      if (quote) { root.dataset.state = 'ready'; say(FAILED + ' ' + RETRY, true); return; }
      root.dataset.state = 'error'; root.dataset.len = lengthOf(FAILED);
      part('message').textContent = FAILED; part('author').textContent = ''; if (part('profile')) part('profile').textContent = '';
      say(RETRY, true); onPaint?.({ message: FAILED, author: '', authorProfile: '' }, 'error');
    };
    const load = async (how) => {
      if (busy) return;
      busy = true; turn += 1; const id = turn;
      root.dataset.state = quote ? 'busy' : 'loading'; root.setAttribute('aria-busy', 'true');
      slow = setTimeout(() => {
        if (quote) { say('명언을 불러오는 중입니다.', true); return; }
        root.dataset.state = 'waiting'; root.dataset.len = lengthOf(WAITING);
        part('message').textContent = WAITING; part('author').textContent = ''; if (part('profile')) part('profile').textContent = '';
        onPaint?.({ message: WAITING, author: '', authorProfile: '' }, 'waiting');
      }, 300);
      try { const q = how === 'today' ? await today() : await random([quote, avoid && await avoid()]); if (id !== turn) return; clearTimeout(slow); say(''); paint(q, how); }
      catch { if (id !== turn) return; clearTimeout(slow); fail(how); }
      finally { if (id === turn) { busy = false; root.removeAttribute('aria-busy'); } }
    };
    ['save', 'copy', 'share'].forEach((n) => act(n).forEach((b) => { b.disabled = true; }));
    act('next').forEach((b) => b.addEventListener('click', () => load('random')));
    act('today').forEach((b) => b.addEventListener('click', () => load('today')));
    act('retry').forEach((b) => b.addEventListener('click', () => load(root.dataset.retry || mode)));
    act('save').forEach((b) => b.addEventListener('click', () => toggle(quote)));
    act('copy').forEach((b) => b.addEventListener('click', async () => say(await copy(quote) ? '문장과 이름을 복사했습니다.' : '복사하지 못했습니다. 문장을 직접 선택해 주세요.')));
    act('share').forEach((b) => b.addEventListener('click', async () => {
      if (navigator.share) { try { await navigator.share({ text: asText(quote) }); return; } catch (e) { if (e.name === 'AbortError') return; } }
      say(await copy(quote) ? '이 브라우저에는 공유 창이 없어 문장을 복사했습니다.' : '공유하지 못했습니다. 문장을 직접 선택해 주세요.');
    }));
    listeners.add(syncSave);
    load(mode);
    return { load, show: (q) => { turn += 1; busy = false; clearTimeout(slow); root.removeAttribute('aria-busy'); say(''); paint(q, 'saved'); }, get quote() { return quote; } };
  }

  /* 저장한 문장 목록. 줄의 모양은 각 시안의 <template> 이 정한다. */
  function list(root, { onPick, format = (text) => text } = {}) {
    const items = root.querySelector('[data-items]'), tpl = root.querySelector('template');
    const empty = root.querySelector('[data-empty]'), undo = root.querySelector('[data-act="undo"]');
    let before = null, timer = 0;
    undo.addEventListener('click', () => { if (before && !isSaved(before.q)) commit(saved.toSpliced(before.at, 0, before.q)); before = null; undo.hidden = true; });
    onSaved((all) => {
      items.replaceChildren(...all.map((q, i) => {
        const row = tpl.content.cloneNode(true);
        const set = (name, text) => { const el = row.querySelector('[data-' + name + ']'); if (el) el.replaceChildren(text); };
        set('message', format(q.message)); set('author', q.author); set('chars', count(q.message) + '자');
        row.firstElementChild.dataset.len = lengthOf(q.message);
        row.querySelector('[data-pick]').addEventListener('click', () => onPick?.(q, i));
        const remove = row.querySelector('[data-remove]');
        remove.setAttribute('aria-label', q.author + '의 문장 지우기');
        remove.addEventListener('click', () => {
          before = { q, at: saved.findIndex((s) => same(s, q)) }; toggle(q); undo.hidden = false; undo.focus();
          clearTimeout(timer); timer = setTimeout(() => { undo.hidden = true; before = null; }, 8000);
        });
        return row;
      }));
      items.hidden = !all.length; empty.hidden = Boolean(all.length);
      document.querySelectorAll('[data-count]').forEach((el) => { el.textContent = all.length; });
    });
  }
  return { card, list, now, count, today };
})();
