// Load with `%load ./scripts/omp-browser-bridge.js` in an OMP JavaScript Eval cell.
// Then `await runOmpBrowserRail({ command: ['cargo', 'test', ...] })` in Eval.
// browser is an OMP Eval prelude, not a Node/Bun/Rust dependency. Keep this Eval
// cell active while the child runs: browser host calls cannot run from idle callbacks.
async function runOmpBrowserRail({
  command = ['cargo', 'nextest', 'run', '-p', 'seaglass-test-harness', '--run-ignored', 'only', '--test-threads', '1', '--build-jobs', '1', '--no-fail-fast', '-E', 'package(seaglass-test-harness) & not(binary(postgres_live) | binary(s3_live) | binary(http_webhook_live))'],
  artifactDir = 'target/e2e-all/omp-browser',
  port = Number(process.env.SEAGLASS_OMP_BROWSER_PORT || 8234),
} = {}) {
  if (typeof browser === 'undefined' || typeof browser.open !== 'function') {
    throw new Error('Load this script in OMP JavaScript Eval with its browser prelude');
  }
  await (await import('node:fs/promises')).mkdir(artifactDir, { recursive: true });
  const tabs = new Map();
  const owners = new Map();
  const bridgeErrors = [];
  const requests = [];
  let sequence = 0;
  const json = (value, status = 200) => Response.json(value, { status });
  const fail = (message, status = 400) => json({ error: String(message) }, status);
  const runPage = (tab, fn, ...args) => tab.run(fn, { args, timeout: 60 });
  // OMP's direct screenshot helper currently returns a 1024x640 preview even
  // when the managed page is 1280x800. Capture the real OMP worker page pixels.
  const screenshot = async tab => ({ screenshot: { data: await runPage(tab,
    async ({ page }) => Buffer.from(await page.screenshot({ type: 'png', captureBeyondViewport: false })).toString('base64')) } });
  const pressKey = async (tab, key) => {
    if (typeof key !== 'string') throw new Error('key required');
    const chord = key.split('+');
    if (chord.length === 1) return tab.press(key);
    return runPage(tab, async ({ page }, parts) => {
      const modifiers = parts.slice(0, -1).map(part => {
        if (/^(ctrl|control)$/i.test(part)) return 'Control';
        if (/^(cmd|meta)$/i.test(part)) return 'Meta';
        if (/^shift$/i.test(part)) return 'Shift';
        if (/^alt$/i.test(part)) return 'Alt';
        throw new Error(`unsupported modifier: ${part}`);
      });
      for (const modifier of modifiers) await page.keyboard.down(modifier);
      try { await page.keyboard.press(parts.at(-1)); }
      finally { for (const modifier of modifiers.reverse()) await page.keyboard.up(modifier); }
    }, chord);
  };
  const ownerAlive = pid => {
    try { process.kill(pid, 0); return true; }
    catch (error) { return error?.code !== 'ESRCH'; }
  };
  async function handle(request) {
    const path = new URL(request.url).pathname;
    const parts = path.split('/').filter(Boolean);
    if (parts[0] !== 'v1' || parts[1] !== 'tabs') return fail('unknown route', 404);
    if (request.method === 'GET' && parts.length === 2) return json({ tabs: [...tabs.keys()] });
    let body;
    try { body = request.method === 'POST' ? await request.json() : {}; }
    catch { return fail('invalid JSON'); }
    if (request.method === 'POST' && parts.length === 2) {
      if (!body.url || typeof body.url !== 'string') return fail('url is required');
      // Nextest runs tests in child processes. A SharedSession's static tab
      // cannot send a close request after its process exits.
      for (const [oldId, pid] of owners) {
        if (!ownerAlive(pid)) {
          await tabs.get(oldId)?.close().catch(() => {});
          tabs.delete(oldId);
          owners.delete(oldId);
        }
      }
      const id = `seaglass-omp-${++sequence}`;
      const tab = await browser.open({ name: id, url: body.url, viewport: { width: 1280, height: 800 }, wait_until: 'load', timeout: 60 });
      tabs.set(id, tab);
      const ownerPid = Number(request.headers.get('x-seaglass-owner-pid'));
      if (Number.isSafeInteger(ownerPid) && ownerPid > 0) owners.set(id, ownerPid);
      await tab.run(async ({ page }) => {
        await page.setViewport({ width: 1280, height: 800, deviceScaleFactor: 1 });
        globalThis.seaglassConsole = [];
        page.on('console', message => {
          const level = message.type() === 'warning' ? 'warn' : message.type();
          if (['log', 'warn', 'error'].includes(level)) {
            if (globalThis.seaglassConsole.length === 1000) globalThis.seaglassConsole.shift();
            globalThis.seaglassConsole.push({ level, text: message.text() });
          }
        });
      });
      return json({ id });
    }
    const tab = tabs.get(parts[2]);
    if (!tab) return fail(`tab ${parts[2]} not found`, 404);
    switch (parts.slice(3).join('/')) {
      case 'navigate': await tab.goto(body.url, { waitUntil: 'load' }); return json({ ok: true });
      case 'click':
        await tab.clickAt(body.x, body.y);
        return body.screenshot?.format ? json(await screenshot(tab)) : json({ ok: true });
      case 'type':
        await runPage(tab, async ({ page }, text) => page.keyboard.type(text), body.text);
        return json({ ok: true });
      case 'keyboard/press': await pressKey(tab, body.key); return json({ ok: true });
      case 'batch':
        await pressKey(tab, 'Control+a');
        await runPage(tab, async ({ page }, text) => page.keyboard.type(text), body.text);
        return json({ ok: true });
      case 'scroll':
        await runPage(tab, async ({ page }, x, y, delta) => {
          await page.mouse.move(x, y);
          await page.mouse.wheel({ deltaY: delta });
        }, body.x, body.y, body.delta_y);
        return json({ ok: true });
      case 'mouse/down':
        await tab.mouseMove(body.x, body.y);
        await tab.mouseDown(body.x, body.y);
        return json({ ok: true });
      case 'mouse/move':
        await tab.mouseMove(body.x, body.y);
        return json({ ok: true });
      case 'mouse/up':
        await tab.mouseMove(body.x, body.y);
        await tab.mouseUp(body.x, body.y);
        return json({ ok: true });
      case 'console':
        return json({ entries: await tab.run(async () => {
          const entries = globalThis.seaglassConsole ?? [];
          globalThis.seaglassConsole = [];
          return entries;
        }) });
      case 'screenshot': return json(await screenshot(tab));
      case 'text': return json({ text: await tab.evaluate(selector => selector
        ? [...document.querySelectorAll(selector)].map(el => el.textContent ?? '').join(' ')
        : document.body.innerText, body.selector ?? null) });
      case 'execute': {
        const value = await tab.evaluate(script => eval(script), body.script);
        return json({ result: { value: value === undefined ? null : value } });
      }
      case 'close': await tab.close(); tabs.delete(parts[2]); owners.delete(parts[2]); return json({ ok: true });
      default: return fail('unknown operation', 404);
    }
  }

  const server = Bun.serve({
    hostname: '127.0.0.1', port,
    fetch: request => new Promise(resolve => requests.push({ request, resolve })),
  });
  let child;
  try {
    child = Bun.spawn(command, {
      cwd: process.cwd(),
      env: { ...process.env, CARGO_TARGET_DIR: 'target', RUSTC_WRAPPER: '', SEAGLASS_OMP_BROWSER_PORT: String(port) },
      stdout: 'pipe', stderr: 'pipe',
    });
  } catch (error) {
    server.stop();
    throw error;
  }
  let exited = false;
  const exit = child.exited.then(code => { exited = true; return code; });
  const stdout = new Response(child.stdout).text();
  const stderr = new Response(child.stderr).text();
  display({ bridge: `http://127.0.0.1:${port}/v1`, child: command });
  try {
    while (!exited || requests.length) {
      const pending = requests.shift();
      if (pending) {
        try { pending.resolve(await handle(pending.request)); }
        catch (error) {
          bridgeErrors.push(`${new URL(pending.request.url).pathname}: ${error?.stack ?? error}`);
          pending.resolve(fail(error, 502));
        }
      } else {
        await new Promise(resolve => setTimeout(resolve, 10));
      }
    }
    const [status, out, err] = await Promise.all([exit, stdout, stderr]);
    await Bun.write(`${artifactDir}/stdout.log`, out);
    await Bun.write(`${artifactDir}/stderr.log`, err);
    await Bun.write(`${artifactDir}/bridge-errors.log`, bridgeErrors.join('\n'));
    display({ status, stdout: `${artifactDir}/stdout.log`, stderr: `${artifactDir}/stderr.log`, summary: out.slice(-3000), errors: err.slice(-2500) });
    if (status !== 0) throw new Error(`Browser rail failed (${status}); see ${artifactDir}/stdout.log and stderr.log`);
    return status;
  } finally {
    if (!exited) child.kill();
    try {
      for (const tab of tabs.values()) await tab.close().catch(() => {});
      tabs.clear();
      owners.clear();
    } finally {
      server.stop();
    }
}
}
