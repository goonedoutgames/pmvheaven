import { api } from './api';
import { fail, toast } from './toast.svelte';
import type { Video } from './types';

export interface Playlist {
  _id: string;
  name: string;
  description?: string;
  isPublic?: boolean;
  videos?: string[];
  thumbnailUrl?: string;
  videoThumbnails?: string[];
  validVideoCount?: number;
  videoCount?: number;
  ownerUsername?: string;
}

export const picker = $state<{ video: Video | null; lists: Playlist[]; loading: boolean }>({ video: null, lists: [], loading: false });

export async function loadMine(): Promise<Playlist[]> {
  const r = await api.call<any>('GET', '/user/playlists', { page: 1, limit: 200 });
  return (r?.data ?? r?.playlists ?? []) as Playlist[];
}

export async function openPicker(v: Video) {
  picker.video = v;
  picker.loading = true;
  try {
    picker.lists = await loadMine();
  } catch (e) {
    fail(e);
  } finally {
    picker.loading = false;
  }
}

export async function togglePlaylist(p: Playlist, v: Video) {
  const has = (p.videos ?? []).some((id) => String(id) === v.id);
  try {
    await api.call('PUT', `/playlists/${p._id}/${has ? 'remove-video' : 'add-video'}`, undefined, { videoId: v.id });
    p.videos = has ? (p.videos ?? []).filter((id) => String(id) !== v.id) : [...(p.videos ?? []), v.id];
    toast(has ? `Removed from ${p.name}` : `Added to ${p.name}`, 'ok');
  } catch (e) {
    fail(e);
  }
}

export async function createPlaylist(name: string, isPublic: boolean, v?: Video | null) {
  const r = await api.call<any>('POST', '/playlists', undefined, { name, description: '', isPublic, videos: v ? [v.id] : [] });
  toast(`Created playlist ${name}`, 'ok');
  return r;
}
