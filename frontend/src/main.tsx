import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { ipc, type Model, type ModelRow, type Settings, type Status } from './ipc';

const LANGUAGES: readonly (readonly [code: string, name: string])[] = [
  ['', 'Detect automatically'],
  ['en', 'English'],
  ['es', 'Spanish'],
  ['fr', 'French'],
  ['de', 'German'],
  ['ja', 'Japanese'],
  ['zh', 'Chinese'],
];

function describe(status: Status, settings: Settings): string {
  switch (status.kind) {
    case 'idle':
      return settings.model === null ? 'Download a model below, then press Use.' : 'Press Ctrl+Shift+Space to dictate.';
    case 'recording':
      return 'Listening. Press Ctrl+Shift+Space again to stop.';
    case 'transcribing':
      return 'Transcribing…';
    case 'done':
      return status.text === '' ? 'Heard nothing.' : 'Typed into the app you were using.';
    case 'failed':
      return status.message;
  }
}

function App(): React.JSX.Element {
  const [status, setStatus] = useState<Status>({ kind: 'idle' });
  const [heard, setHeard] = useState('');
  const [settings, setSettings] = useState<Settings | null>(null);
  const [models, setModels] = useState<ModelRow[]>([]);
  const [mics, setMics] = useState<string[]>([]);
  const [progress, setProgress] = useState<ReadonlyMap<Model, number>>(new Map());

  const [version, setVersion] = useState(0);

  const fail = (error: unknown): void => {
    setStatus({ kind: 'failed', message: String(error) });
  };
  const refresh = (): void => {
    setVersion((v) => v + 1);
  };

  useEffect(() => {
    Promise.all([ipc.settings(), ipc.models(), ipc.mics()])
      .then(([s, m, d]) => {
        setSettings(s);
        setModels(m);
        setMics(d);
      })
      .catch((error: unknown) => {
        setStatus({ kind: 'failed', message: String(error) });
      });
  }, [version]);

  useEffect(() => {
    const unlisten = ipc.onStatus((next) => {
      setStatus(next);
      if (next.kind === 'done' && next.text !== '') setHeard(next.text);
    });
    unlisten.catch((error: unknown) => {
      setStatus({ kind: 'failed', message: String(error) });
    });
    return () => {
      void unlisten.then((stop) => {
        stop();
      }, () => undefined);
    };
  }, []);

  if (settings === null) {
    return <p className={status.kind}>{status.kind === 'failed' ? status.message : 'Loading…'}</p>;
  }

  const save = (next: Settings): void => {
    setSettings(next);
    ipc.saveSettings(next).catch(fail);
  };
  const setFraction = (id: Model, fraction: number | null): void => {
    setProgress((old) => {
      const next = new Map(old);
      if (fraction === null) next.delete(id);
      else next.set(id, fraction);
      return next;
    });
  };
  const download = (id: Model): void => {
    setFraction(id, 0);
    ipc
      .download(id, (message) => {
        switch (message.kind) {
          case 'progress':
            setFraction(id, message.total > 0 ? message.done / message.total : 0);
            return;
          case 'failed':
            fail(message.message);
            break;
          case 'done':
            break;
        }
        setFraction(id, null);
        refresh();
      })
      .catch(fail);
  };
  const remove = (id: Model): void => {
    if (settings.model === id) save({ ...settings, model: null });
    ipc.delete(id).then(refresh).catch(fail);
  };

  return (
    <main>
      <header>
        <h1>WhisperType</h1>
        <button type="button" disabled={settings.model === null} onClick={() => void ipc.toggle().catch(fail)}>
          {status.kind === 'recording' ? 'Stop' : 'Start'}
        </button>
      </header>
      <p className={status.kind}>{describe(status, settings)}</p>
      {heard !== '' && (
        <blockquote>
          {heard}
          <button type="button" onClick={() => void navigator.clipboard.writeText(heard).catch(fail)}>
            Copy
          </button>
        </blockquote>
      )}

      <h2>Model</h2>
      {models.map(({ id, megabytes, downloaded }) => {
        const fraction = progress.get(id);
        return (
          <div className="row" key={id}>
            <span>
              {id} <small>{megabytes} MB</small>
            </span>
            {fraction !== undefined ? (
              <progress value={fraction} />
            ) : !downloaded ? (
              <button type="button" onClick={() => { download(id); }}>Download</button>
            ) : (
              <span>
                <button type="button" disabled={settings.model === id} onClick={() => { save({ ...settings, model: id }); }}>
                  {settings.model === id ? 'In use' : 'Use'}
                </button>
                <button type="button" onClick={() => { remove(id); }}>Delete</button>
              </span>
            )}
          </div>
        );
      })}

      <h2>Microphone</h2>
      <select value={settings.mic ?? ''} onChange={(e) => { save({ ...settings, mic: e.target.value || null }); }}>
        <option value="">System default</option>
        {mics.map((mic) => (
          <option key={mic}>{mic}</option>
        ))}
      </select>

      <h2>Language</h2>
      <select value={settings.language ?? ''} onChange={(e) => { save({ ...settings, language: e.target.value || null }); }}>
        {LANGUAGES.map(([code, name]) => (
          <option key={code} value={code}>
            {name}
          </option>
        ))}
      </select>
    </main>
  );
}

const root = document.getElementById('root');
if (root !== null) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
