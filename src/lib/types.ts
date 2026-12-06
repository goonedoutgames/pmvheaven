export interface MusicTrack { artist: string; song: string }

export interface Video {
  id: string;
  title: string;
  uploader: string;
  uploaderId?: string | null;
  uploaderAvatarUrl?: string | null;
  thumbnailUrl: string;
  thumbnailSm?: string | null;
  previewUrl?: string | null;
  views: number;
  durationSeconds: number;
  aspectRatio: number;
  width: number;
  height: number;
  likes: number;
  dislikes: number;
  rating: number;
  tags: string[];
  stars: string[];
  music: MusicTrack[];
  uploadDate: string;
  isRemix: boolean;
  hasVoiceOver: boolean;
  hasExtremeContent: boolean;
  hlsMasterPlaylistUrl?: string | null;
  videoUrl?: string | null;
}

export interface HlsVariant { resolution: string; width: number; height: number; bandwidth: number; playlistUrl: string }
export interface TimelineThumb { url: string; time: number }

export interface VideoDetail extends Video {
  description: string;
  hlsEnabled: boolean;
  hlsVariants: HlsVariant[];
  favorites: number;
  creators: string[];
  timelineThumbnails: TimelineThumb[];
  watchProgress: number;
  isLiked: boolean;
  isDisliked: boolean;
  isFavorited: boolean;
  isWatchLater: boolean;
}

export interface Page<T> { items: T[]; page: number; total: number; totalPages: number; hasNext: boolean }

export interface Account { id: string; username: string; email?: string | null; avatarUrl?: string | null }

export interface AppInfo {
  version: string;
  proxyBase: string;
  device: string;
  deviceName: string;
  dataDir: string;
  account: Account | null;
  platform: string;
  v2DbFound: boolean;
}

export interface HistoryItem {
  video: Video;
  lastWatched: number;
  firstWatched: number;
  plays: number;
  position: number;
  duration: number;
}

export interface MarkItem { key: string; video: Video | null; data: any; ts: number }

export interface SyncConfig { provider: '' | 'local' | 'dropbox' | 'gdrive'; localPath?: string | null; dropboxAppKey?: string | null; googleClientId?: string | null; label?: string | null }
export interface SyncReport { pulledFiles: number; newEvents: number; pushedEvents: number; compacted: boolean; finishedAt: number }
export interface SyncInfo {
  config: SyncConfig;
  status: { running: boolean; last: SyncReport | null; error: string | null; label: string | null };
  dropboxReady: boolean;
  googleReady: boolean;
  redirectUri: string;
}

export interface LibraryStats { history: number; favorites: number; watchLater: number; events: number }

export type Query = [string, string][];
