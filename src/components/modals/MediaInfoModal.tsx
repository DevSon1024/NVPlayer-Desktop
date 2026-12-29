import React, { useCallback, useEffect, useState } from 'react';
import {
  Info,
  X,
  Copy,
  Check,
  RefreshCw,
  Film,
  Palette,
  Headphones,
  Layers,
  Cpu,
  Sparkles,
} from 'lucide-react';
import type { MediaInfo, MediaItem } from '../../services/desktop-types';
import { desktopAPI } from '../../services/desktop-api';
import {
  formatBitrate,
  formatBytes,
  formatFps,
  formatOrDash,
  formatSampleRate,
  formatTime,
} from '../../utils/formatters';

type MediaInfoTab = 'overview' | 'video' | 'audio' | 'tracks';

export interface MediaInfoModalProps {
  isOpen: boolean;
  onClose: () => void;
  mediaItem?: MediaItem | null;
  currentPlayingPath?: string | null;
}

function buildStaticMediaInfo(item: MediaItem): MediaInfo {
  const extMatch = item.fileName.match(/\.([a-zA-Z0-9]+)$/);
  const ext = extMatch?.[1]?.toLowerCase() ?? null;
  const aspect =
    item.videoWidth && item.videoHeight && item.videoHeight > 0
      ? item.videoWidth / item.videoHeight
      : null;
  const isNetwork = /^(https?|rtsp|rtsps|rtmp|rtmps|mms|udp):\/\//i.test(item.filePath);

  return {
    loaded: true,
    general: {
      filename: item.fileName,
      path: item.filePath,
      fileFormat: ext,
      fileSize: item.fileSize,
      duration: item.duration,
      isNetworkStream: isNetwork,
      demuxerCacheDuration: null,
    },
    video: {
      codec: item.videoCodec ?? null,
      codecName: item.videoCodec ?? null,
      width: item.videoWidth ?? null,
      height: item.videoHeight ?? null,
      displayWidth: item.videoWidth ?? null,
      displayHeight: item.videoHeight ?? null,
      aspect,
      containerFps: item.fps ?? null,
      estimatedFps: null,
      bitrate: null,
      hwdecCurrent: null,
      droppedFrames: null,
      decoderDroppedFrames: null,
    },
    color: {
      pixelFormat: null,
      hwPixelFormat: null,
      primaries: null,
      gamma: null,
      colormatrix: null,
      colorlevels: null,
      sigPeak: null,
      light: null,
      hdrFormat: null,
    },
    audio: {
      codec: item.audioCodec ?? null,
      codecName: item.audioCodec ?? null,
      bitrate: null,
      sampleRate: null,
      channels: null,
      channelCount: null,
      sampleFormat: null,
    },
    tracks: [],
  };
}

const InfoRow: React.FC<{ label: string; value: string; mono?: boolean }> = ({
  label,
  value,
  mono = false,
}) => (
  <div className="flex items-center justify-between gap-4 py-1.5 border-b border-border/50 last:border-b-0">
    <span className="text-xs text-muted-foreground shrink-0">{label}</span>
    <span
      className={`text-xs text-foreground text-right truncate max-w-[300px] ${
        mono ? 'font-mono' : 'font-medium'
      }`}
      title={value}
    >
      {value}
    </span>
  </div>
);

export const MediaInfoModal: React.FC<MediaInfoModalProps> = ({
  isOpen,
  onClose,
  mediaItem = null,
  currentPlayingPath = null,
}) => {
  const [activeTab, setActiveTab] = useState<MediaInfoTab>('overview');
  const [info, setInfo] = useState<MediaInfo | null>(null);
  const [liveRefresh, setLiveRefresh] = useState(false);
  const [copied, setCopied] = useState(false);

  const isLiveTarget = !mediaItem || (Boolean(currentPlayingPath) && mediaItem.filePath === currentPlayingPath);

  const fetchMediaInfo = useCallback(async () => {
    if (!isLiveTarget && mediaItem) {
      setInfo(buildStaticMediaInfo(mediaItem));
      return;
    }
    try {
      const data = await desktopAPI.getMediaInfo();
      setInfo(data);
    } catch (err) {
      console.error('Failed to fetch media info:', err);
    }
  }, [isLiveTarget, mediaItem]);

  useEffect(() => {
    if (!isOpen) return;
    if (!isLiveTarget && liveRefresh) {
      setLiveRefresh(false);
    }
    fetchMediaInfo();
  }, [isOpen, isLiveTarget, liveRefresh, fetchMediaInfo]);

  useEffect(() => {
    if (!isOpen || !liveRefresh || !isLiveTarget) return;
    const timer = setInterval(() => {
      fetchMediaInfo();
    }, 1000);
    return () => clearInterval(timer);
  }, [isOpen, liveRefresh, isLiveTarget, fetchMediaInfo]);

  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [isOpen, onClose]);

  if (!isOpen) return null;

  const handleCopySummary = async () => {
    if (!info || !info.loaded) return;
    const lines = [
      `Nosved Player - Media Properties`,
      `File: ${formatOrDash(info.general.filename)}`,
      `Path: ${formatOrDash(info.general.path)}`,
      `Container: ${formatOrDash(info.general.fileFormat)} | Size: ${formatBytes(info.general.fileSize)} | Duration: ${formatTime(info.general.duration)}`,
      `Video: ${formatOrDash(info.video.codec)} (${formatOrDash(info.video.width)}x${formatOrDash(info.video.height)}) @ ${formatFps(info.video.containerFps)} | Bitrate: ${formatBitrate(info.video.bitrate)} | HWDEC: ${formatOrDash(info.video.hwdecCurrent)}`,
      `Color / HDR: ${formatOrDash(info.color.hdrFormat)} | Pixel Format: ${formatOrDash(info.color.pixelFormat)} | Primaries: ${formatOrDash(info.color.primaries)} | Gamma: ${formatOrDash(info.color.gamma)} | Matrix: ${formatOrDash(info.color.colormatrix)}`,
      `Audio: ${formatOrDash(info.audio.codec)} | ${formatSampleRate(info.audio.sampleRate)} | ${formatOrDash(info.audio.channels)} | Bitrate: ${formatBitrate(info.audio.bitrate)}`,
      `Tracks (${info.tracks.length}): ${info.tracks
        .map((t) => `#${t.id} [${t.type}] ${t.title || t.lang || 'Untitled'}${t.selected ? ' *' : ''}`)
        .join(', ')}`,
    ];
    try {
      await navigator.clipboard.writeText(lines.join('\n'));
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // Ignore clipboard permission errors
    }
  };

  const tabClass = (tab: MediaInfoTab) =>
    `inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors cursor-pointer border-none ${
      activeTab === tab
        ? 'bg-primary-container text-on-primary-container shadow-sm'
        : 'bg-transparent text-muted-foreground hover:bg-surface-elevated hover:text-foreground'
    }`;

  return (
    <div
      className="fixed inset-0 bg-black/65 backdrop-blur-sm flex items-center justify-center z-50 p-3 select-none"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-label="Media Info and Properties"
    >
      <div
        className="bg-surface border border-border rounded-2xl p-6 max-sm:p-4 shadow-2xl flex flex-col gap-4 w-[min(calc(100vw-24px),600px)] max-h-[calc(100vh-24px)] overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between pb-3 border-b border-border gap-3">
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="w-8 h-8 rounded-xl bg-primary-container text-primary flex items-center justify-center shrink-0">
              <Info size={18} />
            </div>
            <div className="flex flex-col min-w-0">
              <span className="text-base font-bold text-foreground truncate">
                Media Properties
              </span>
              <span className="text-[11px] text-muted-foreground truncate">
                {info?.loaded ? formatOrDash(info.general.filename) : 'No media loaded'}
              </span>
            </div>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            {isLiveTarget ? (
              <button
                type="button"
                onClick={() => setLiveRefresh((prev) => !prev)}
                className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                  liveRefresh
                    ? 'bg-primary/15 text-primary border-primary/30'
                    : 'bg-surface-muted text-muted-foreground border-border hover:text-foreground'
                }`}
                title="Refresh live stats every 1s while modal is open"
              >
                <RefreshCw size={12} className={liveRefresh ? 'animate-spin' : ''} />
                <span>Live 1s</span>
              </button>
            ) : (
              <span className="px-2.5 py-1 rounded-lg text-[11px] font-semibold bg-surface-muted text-muted-foreground border border-border">
                Library Metadata
              </span>
            )}

            <button
              type="button"
              onClick={handleCopySummary}
              disabled={!info?.loaded}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-[11px] font-semibold bg-surface-elevated hover:bg-surface-muted text-foreground border border-border transition-colors cursor-pointer disabled:opacity-40"
              title="Copy Technical Info"
            >
              {copied ? <Check size={12} className="text-emerald-400" /> : <Copy size={12} />}
              <span>{copied ? 'Copied!' : 'Copy'}</span>
            </button>

            <button
              type="button"
              className="p-1.5 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-elevated transition-colors cursor-pointer border-none bg-transparent"
              onClick={onClose}
              aria-label="Close"
            >
              <X size={16} />
            </button>
          </div>
        </div>

        {/* Navigation Tabs */}
        <div className="flex items-center gap-1.5 flex-wrap">
          <button type="button" className={tabClass('overview')} onClick={() => setActiveTab('overview')}>
            <Film size={14} />
            <span>Overview</span>
          </button>
          <button type="button" className={tabClass('video')} onClick={() => setActiveTab('video')}>
            <Palette size={14} />
            <span>Video &amp; Color</span>
          </button>
          <button type="button" className={tabClass('audio')} onClick={() => setActiveTab('audio')}>
            <Headphones size={14} />
            <span>Audio</span>
          </button>
          <button type="button" className={tabClass('tracks')} onClick={() => setActiveTab('tracks')}>
            <Layers size={14} />
            <span>Streams ({info?.tracks.length ?? 0})</span>
          </button>
        </div>

        {/* Content */}
        <div className="flex-1 overflow-y-auto pr-1 flex flex-col gap-3">
          {!info || !info.loaded ? (
            <div className="py-12 flex flex-col items-center justify-center gap-2 text-center text-muted-foreground">
              <Info size={32} className="opacity-40" />
              <span className="text-sm font-medium text-foreground">No Active Media</span>
              <span className="text-xs">Open a video file or network stream to inspect its properties.</span>
            </div>
          ) : (
            <>
              {activeTab === 'overview' && (
                <div className="flex flex-col gap-3">
                  {/* Quick Badges */}
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="inline-flex items-center gap-1 text-[11px] font-mono font-semibold px-2.5 py-1 rounded-full bg-primary-container text-on-primary-container border border-primary/20">
                      <Cpu size={12} />
                      HWDEC: {info.video.hwdecCurrent && info.video.hwdecCurrent !== 'no' ? info.video.hwdecCurrent.toUpperCase() : 'SW'}
                    </span>
                    {info.color.hdrFormat && (
                      <span className="inline-flex items-center gap-1 text-[11px] font-mono font-semibold px-2.5 py-1 rounded-full bg-surface-elevated text-foreground border border-border">
                        <Sparkles size={12} className="text-primary" />
                        {info.color.hdrFormat}
                      </span>
                    )}
                    {info.general.isNetworkStream && (
                      <span className="text-[11px] font-mono font-semibold px-2.5 py-1 rounded-full bg-primary/15 text-primary border border-primary/30">
                        Network Stream
                      </span>
                    )}
                  </div>

                  <div className="rounded-xl p-3.5 bg-surface-muted/60 border border-border">
                    <InfoRow label="File / Stream Name" value={formatOrDash(info.general.filename)} />
                    <InfoRow label="Location" value={formatOrDash(info.general.path)} mono />
                    <InfoRow label="Container Format" value={formatOrDash(info.general.fileFormat)} mono />
                    <InfoRow label="File Size" value={formatBytes(info.general.fileSize)} mono />
                    <InfoRow
                      label="Duration"
                      value={
                        info.general.duration && info.general.duration > 0
                          ? formatTime(info.general.duration)
                          : info.general.isNetworkStream
                          ? 'Live / Unbounded'
                          : '—'
                      }
                      mono
                    />
                    {info.general.isNetworkStream && (
                      <InfoRow
                        label="Demuxer Cache"
                        value={
                          info.general.demuxerCacheDuration !== null
                            ? `${info.general.demuxerCacheDuration.toFixed(1)}s`
                            : '—'
                        }
                        mono
                      />
                    )}
                  </div>
                </div>
              )}

              {activeTab === 'video' && (
                <div className="flex flex-col gap-3">
                  <div className="rounded-xl p-3.5 bg-surface-muted/60 border border-border">
                    <InfoRow label="Video Codec" value={formatOrDash(info.video.codec)} />
                    <InfoRow label="Codec Format" value={formatOrDash(info.video.codecName)} mono />
                    <InfoRow
                      label="Resolution"
                      value={
                        info.video.width && info.video.height
                          ? `${info.video.width} x ${info.video.height}`
                          : '—'
                      }
                      mono
                    />
                    <InfoRow
                      label="Display Resolution"
                      value={
                        info.video.displayWidth && info.video.displayHeight
                          ? `${info.video.displayWidth} x ${info.video.displayHeight}`
                          : '—'
                      }
                      mono
                    />
                    <InfoRow
                      label="Aspect Ratio"
                      value={info.video.aspect ? info.video.aspect.toFixed(3) : '—'}
                      mono
                    />
                    <InfoRow label="Container FPS" value={formatFps(info.video.containerFps)} mono />
                    <InfoRow label="Estimated Real-Time FPS" value={formatFps(info.video.estimatedFps)} mono />
                    <InfoRow label="Video Bitrate" value={formatBitrate(info.video.bitrate)} mono />
                    <InfoRow label="Hardware Decoder" value={formatOrDash(info.video.hwdecCurrent)} mono />
                    <InfoRow
                      label="Dropped Frames (VO / Decoder)"
                      value={`${formatOrDash(info.video.droppedFrames)} / ${formatOrDash(info.video.decoderDroppedFrames)}`}
                      mono
                    />
                  </div>

                  <div className="rounded-xl p-3.5 bg-surface-muted/60 border border-border">
                    <InfoRow label="Dynamic Range" value={formatOrDash(info.color.hdrFormat)} />
                    <InfoRow label="Pixel Format" value={formatOrDash(info.color.pixelFormat)} mono />
                    <InfoRow label="HW Pixel Format" value={formatOrDash(info.color.hwPixelFormat)} mono />
                    <InfoRow label="Color Primaries" value={formatOrDash(info.color.primaries)} mono />
                    <InfoRow label="Transfer / Gamma" value={formatOrDash(info.color.gamma)} mono />
                    <InfoRow label="Color Matrix" value={formatOrDash(info.color.colormatrix)} mono />
                    <InfoRow label="Color Levels" value={formatOrDash(info.color.colorlevels)} mono />
                    <InfoRow
                      label="Peak Luminance (sig-peak)"
                      value={info.color.sigPeak ? `${info.color.sigPeak.toFixed(2)}x` : '—'}
                      mono
                    />
                  </div>
                </div>
              )}

              {activeTab === 'audio' && (
                <div className="rounded-xl p-3.5 bg-surface-muted/60 border border-border">
                  <InfoRow label="Audio Codec" value={formatOrDash(info.audio.codec)} />
                  <InfoRow label="Codec Name" value={formatOrDash(info.audio.codecName)} mono />
                  <InfoRow label="Audio Bitrate" value={formatBitrate(info.audio.bitrate)} mono />
                  <InfoRow label="Sample Rate" value={formatSampleRate(info.audio.sampleRate)} mono />
                  <InfoRow label="Channel Layout" value={formatOrDash(info.audio.channels)} mono />
                  <InfoRow label="Channel Count" value={formatOrDash(info.audio.channelCount)} mono />
                  <InfoRow label="Sample Format" value={formatOrDash(info.audio.sampleFormat)} mono />
                </div>
              )}

              {activeTab === 'tracks' && (
                <div className="flex flex-col gap-2">
                  {info.tracks.length === 0 ? (
                    <div className="py-8 text-center text-xs text-muted-foreground">
                      No streams reported by demuxer.
                    </div>
                  ) : (
                    info.tracks.map((track) => (
                      <div
                        key={`${track.type}-${track.id}`}
                        className={`rounded-xl p-3 border flex items-center justify-between gap-3 ${
                          track.selected
                            ? 'bg-primary-container/25 border-primary/40'
                            : 'bg-surface-muted/50 border-border'
                        }`}
                      >
                        <div className="flex flex-col min-w-0 gap-0.5">
                          <div className="flex items-center gap-2">
                            <span className="text-[10px] font-mono font-bold uppercase px-1.5 py-0.5 rounded bg-surface-elevated border border-border text-primary">
                              {track.type} #{track.id}
                            </span>
                            <span className="text-xs font-semibold text-foreground truncate">
                              {track.title || track.lang || 'Untitled Stream'}
                            </span>
                            {track.selected && (
                              <span className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-primary text-primary-foreground">
                                Active
                              </span>
                            )}
                            {track.isDefault && (
                              <span className="text-[10px] px-1.5 py-0.5 rounded bg-surface-elevated text-muted-foreground border border-border">
                                Default
                              </span>
                            )}
                            {track.forced && (
                              <span className="text-[10px] px-1.5 py-0.5 rounded bg-surface-elevated text-muted-foreground border border-border">
                                Forced
                              </span>
                            )}
                            {track.external && (
                              <span className="text-[10px] px-1.5 py-0.5 rounded bg-surface-elevated text-muted-foreground border border-border">
                                External
                              </span>
                            )}
                          </div>
                          <span className="text-[11px] font-mono text-muted-foreground truncate">
                            Codec: {formatOrDash(track.codec)}
                            {track.demuxW && track.demuxH ? ` | ${track.demuxW}x${track.demuxH}` : ''}
                            {track.demuxFps ? ` @ ${formatFps(track.demuxFps)}` : ''}
                            {track.demuxChannels ? ` | ${track.demuxChannels}` : ''}
                            {track.demuxSamplerate ? ` | ${formatSampleRate(track.demuxSamplerate)}` : ''}
                          </span>
                        </div>
                      </div>
                    ))
                  )}
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
};
