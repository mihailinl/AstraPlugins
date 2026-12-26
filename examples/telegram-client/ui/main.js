// SPDX-License-Identifier: MPL-2.0
// Says whether the bot runs and, if not, what to do. Every sentence comes from the plugin,
// already in Astra's language.
const container = document.getElementById('app');
const COLORS = {ok: '#2e9e5b', todo: '#c98a1b', wait: '#8a8f98', problem: '#d1453b'};
try {
  const ui = await astra.loadUi({apiVersion: 1}), {h} = ui;
  let root, drawn = '', timer;
  const draw = status => {
    const tree = h(ui.Section, {title: 'Telegram Bot'},
      h('div', {role: 'status', style: {display: 'flex', flexDirection: 'column', gap: '12px'}},
        h('strong', {style: {display: 'flex', alignItems: 'center', gap: '8px', fontSize: '16px'}},
          h('span', {'aria-hidden': true, style: {flex: 'none', width: '10px', height: '10px', borderRadius: '50%', background: COLORS[status.look]}}),
          status.title),
        h('span', null, status.text),
        status.steps.length
          ? h('ol', {style: {margin: 0, paddingInlineStart: '20px', display: 'grid', gap: '6px'}},
              status.steps.map((step, n) => h('li', {key: n}, step)))
          : null));
    if (root) root.render(tree); else root = ui.mount(container, tree);
  };
  const refresh = async () => {
    try {
      const answer = await astra.callBackend('status', {});
      const text = typeof answer === 'string' ? answer : JSON.stringify(answer);
      if (text !== drawn) {draw(JSON.parse(text)); drawn = text;}
    } catch (error) {if (!root) container.textContent = String(error?.message ?? error);}
    timer = setTimeout(refresh, 3000);
  };
  await refresh();
  window.addEventListener('pagehide', () => {clearTimeout(timer); root?.unmount();}, {once: true});
} catch (error) {container.textContent = 'Update Astra to use this page. ' + String(error?.message ?? error);}
