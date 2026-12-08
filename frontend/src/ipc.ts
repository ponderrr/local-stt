// Typed wrappers for every backend command. These types mirror the serde types in
// backend/src; `invoke<T>` is the one place the backend's JSON is trusted unchecked.
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export type Model = 'base' | 'small' | 'large-v3-turbo';

export type ModelRow = { id: Model; megabytes: number; downloaded: boolean };

export type Settings = { model: Model | null; mic: string | null; language: string | null };

export type Status =
  | { kind: 'idle' }
  | { kind: 'recording' }
  | { kind: 'transcribing' }
  | { kind: 'done'; text: string }
  | { kind: 'failed'; message: string };

export type Download =
  | { kind: 'progress'; done: number; total: number }
  | { kind: 'done' }
  | { kind: 'failed'; message: string };

export const ipc = {
  toggle: (): Promise<null> => invoke('toggle'),
  settings: (): Promise<Settings> => invoke('settings'),
  saveSettings: (settings: Settings): Promise<null> => invoke('save_settings', { settings }),
  models: (): Promise<ModelRow[]> => invoke('models'),
  mics: (): Promise<string[]> => invoke('mics'),
  delete: (model: Model): Promise<null> => invoke('delete', { model }),
  download: (model: Model, onMessage: (message: Download) => void): Promise<null> =>
    invoke('download', { model, channel: new Channel(onMessage) }),
  onStatus: (handler: (status: Status) => void): Promise<UnlistenFn> =>
    listen<Status>('status', (event) => {
      handler(event.payload);
    }),
};
