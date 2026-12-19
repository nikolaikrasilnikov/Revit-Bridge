import net from 'node:net';
import os from 'node:os';
import path from 'node:path';

export function pipeAddress(pipeName) {
  if (!pipeName || typeof pipeName !== 'string') return null;
  if (pipeName.startsWith('\\\\.\\pipe\\') || pipeName.startsWith('/')) return pipeName;
  if (process.platform !== 'win32') return path.join(os.tmpdir(), `${pipeName}.sock`);
  return `\\\\.\\pipe\\${pipeName}`;
}

export function pipeRequest(pipeName, payload, timeoutMs = 1500) {
  const target = pipeAddress(pipeName);
  if (!target) return Promise.reject(new Error('Invalid pipe name'));
  return new Promise((resolve, reject) => {
    let settled = false;
    let buffer = '';
    const socket = net.createConnection(target);
    const finish = (fn, value) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      socket.destroy();
      fn(value);
    };
    const timer = setTimeout(() => finish(reject, new Error('Pipe request timed out')), Math.max(200, timeoutMs));
    socket.setEncoding('utf8');
    socket.on('connect', () => {
      socket.write(`${JSON.stringify(payload)}\n`);
    });
    socket.on('data', chunk => {
      buffer += chunk;
      const nl = buffer.indexOf('\n');
      if (nl !== -1) {
        const line = buffer.slice(0, nl).trim();
        try { finish(resolve, JSON.parse(line)); }
        catch (err) { finish(reject, err); }
      } else if (buffer.length > 5_000_000) {
        finish(reject, new Error('Pipe response too large'));
      }
    });
    socket.on('error', err => finish(reject, err));
    socket.on('end', () => {
      if (!settled) {
        const line = buffer.trim();
        if (line) {
          try { finish(resolve, JSON.parse(line)); return; } catch { /* fall through */ }
        }
        finish(reject, new Error('Pipe closed before response'));
      }
    });
  });
}

export async function pipeWake(session) {
  if (!session?.pipeName || !session?.sessionId) return false;
  try {
    const reply = await pipeRequest(session.pipeName, { op: 'wake', sessionId: session.sessionId }, 500);
    return Boolean(reply?.ok && reply?.woken);
  } catch {
    return false;
  }
}

export async function pipeWaitResult(session, jobId, timeoutMs) {
  if (!session?.pipeName || !session?.sessionId || timeoutMs <= 0) return null;
  try {
    const clamped = Math.max(50, Math.min(10000, Math.floor(timeoutMs)));
    const reply = await pipeRequest(
      session.pipeName,
      { op: 'wait', sessionId: session.sessionId, jobId, timeoutMs: clamped },
      clamped + 1000
    );
    if (reply?.ok && reply?.done && reply?.result && typeof reply.result === 'object') {
      return reply.result;
    }
    return null;
  } catch {
    return null;
  }
}
