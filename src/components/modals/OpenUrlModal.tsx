import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  Globe,
  X,
  Play,
  ClipboardPaste,
  ChevronDown,
  ChevronUp,
  Trash2,
  AlertCircle,
  Radio,
  CheckCircle2,
  Info,
} from 'lucide-react';
import type {
  NetworkStreamOptions,
  RecentStreamEntry,
  YtdlpAvailability,
} from '../../services/desktop-types';
import { desktopAPI } from '../../services/desktop-api';
import { formatDate } from '../../utils/formatters';

export interface OpenUrlModalProps {
  isOpen: boolean;
  onClose: () => void;
  onPlayStream: (url: string, options?: NetworkStreamOptions) => Promise<void>;
  recentStreams: RecentStreamEntry[];
  onRemoveRecentStream: (url: string) => void;
  onClearRecentStreams: () => void;
}

const YTDL_QUALITY_OPTIONS = [
  { label: 'Best Available', value: 'bestvideo+bestaudio/best' },
  { label: '1080p HD', value: 'bestvideo[height<=1080]+bestaudio/best' },
  { label: '720p HD', value: 'bestvideo[height<=720]+bestaudio/best' },
  { label: 'Audio Only', value: 'bestaudio/best' },
];

const SUPPORTED_STREAM_PREFIXES = [
  'http://',
  'https://',
  'rtsp://',
  'rtsps://',
  'rtmp://',
  'rtmps://',
  'mms://',
  'udp://',
];

export function detectStreamProtocol(rawUrl: string): {
  valid: boolean;
  badge: string;
  isYtdlpSite: boolean;
  error?: string;
} {
  const trimmed = rawUrl.trim();
  if (!trimmed) {
    return { valid: false, badge: 'Stream URL', isYtdlpSite: false };
  }
  if (/\s/.test(trimmed)) {
    return {
      valid: false,
      badge: 'Invalid',
      isYtdlpSite: false,
      error: 'URL must not contain spaces',
    };
  }

  const lower = trimmed.toLowerCase();
  const matched = SUPPORTED_STREAM_PREFIXES.find((p) => lower.startsWith(p));
  if (!matched) {
    return {
      valid: false,
      badge: 'Unsupported',
      isYtdlpSite: false,
      error: 'Use http://, https://, rtsp://, rtmp://, mms://, or udp://',
    };
  }

  const authority = trimmed.slice(matched.length).split(/[/?#]/)[0];
  if (!authority) {
    return {
      valid: false,
      badge: 'Incomplete',
      isYtdlpSite: false,
      error: 'URL must include a valid host or address',
    };
  }

  if (lower.includes('.m3u8')) {
    return { valid: true, badge: 'HLS (.m3u8)', isYtdlpSite: false };
  }
  if (lower.includes('.mpd')) {
    return { valid: true, badge: 'DASH (.mpd)', isYtdlpSite: false };
  }
  if (lower.startsWith('rtsp://') || lower.startsWith('rtsps://')) {
    return { valid: true, badge: 'RTSP', isYtdlpSite: false };
  }
  if (lower.startsWith('rtmp://') || lower.startsWith('rtmps://')) {
    return { valid: true, badge: 'RTMP', isYtdlpSite: false };
  }
  if (lower.startsWith('udp://') || lower.startsWith('mms://')) {
    return { valid: true, badge: matched.replace('://', '').toUpperCase(), isYtdlpSite: false };
  }
  if (/\.(mp4|mkv|webm|mov|avi|ts|flv|m4v)(\?|#|$)/i.test(lower)) {
    return { valid: true, badge: 'Direct HTTP', isYtdlpSite: false };
  }
  return { valid: true, badge: 'HTTP / yt-dlp', isYtdlpSite: true };
}

export const OpenUrlModal: React.FC<OpenUrlModalProps> = ({
  isOpen,
  onClose,
  onPlayStream,
  recentStreams,
  onRemoveRecentStream,
  onClearRecentStreams,
}) => {
  const [url, setUrl] = useState('');
  const [title, setTitle] = useState('');
  const [ytdlFormat, setYtdlFormat] = useState(YTDL_QUALITY_OPTIONS[0]!.value);
  const [userAgent, setUserAgent] = useState('');
  const [referrer, setReferrer] = useState('');
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [clipboardUrl, setClipboardUrl] = useState<string | null>(null);
  const [ytdlpStatus, setYtdlpStatus] = useState<YtdlpAvailability | null>(null);
  const [isLoading, setIsLoading] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!isOpen) return;

    setErrorMsg(null);
    setIsLoading(false);
    setTimeout(() => inputRef.current?.focus(), 30);

    desktopAPI
      .checkYtdlpAvailable()
      .then(setYtdlpStatus)
      .catch(() => setYtdlpStatus({ available: false, binary: null, version: null }));

    if (typeof navigator !== 'undefined' && navigator.clipboard?.readText) {
      navigator.clipboard
        .readText()
        .then((text) => {
          const trimmed = text.trim();
          const detected = detectStreamProtocol(trimmed);
          if (detected.valid) {
            setClipboardUrl(trimmed);
          } else {
            setClipboardUrl(null);
          }
        })
        .catch(() => setClipboardUrl(null));
    }
  }, [isOpen]);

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

  const protocolInfo = useMemo(() => detectStreamProtocol(url), [url]);

  if (!isOpen) return null;

  const handleSubmit = async (targetUrl?: string) => {
    const finalUrl = (targetUrl ?? url).trim();
    const check = detectStreamProtocol(finalUrl);
    if (!finalUrl) {
      setErrorMsg('Please enter a stream or video URL');
      return;
    }
    if (!check.valid) {
      setErrorMsg(check.error || 'Invalid stream URL');
      return;
    }

    setErrorMsg(null);
    setIsLoading(true);
    try {
      await onPlayStream(finalUrl, {
        title: title.trim() || undefined,
        ytdlFormat,
        userAgent: userAgent.trim() || undefined,
        referrer: referrer.trim() || undefined,
      });
      onClose();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setIsLoading(false);
    }
  };

  return (
    <div
      className="fixed inset-0 bg-black/65 backdrop-blur-sm flex items-center justify-center z-50 p-3 select-none"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-label="Open Network Stream"
    >
      <div
        className="bg-surface border border-border rounded-2xl p-6 max-sm:p-4 shadow-2xl flex flex-col gap-4 w-[min(calc(100vw-24px),540px)] max-h-[calc(100vh-24px)] overflow-y-auto"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between pb-3 border-b border-border">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-xl bg-primary-container text-primary flex items-center justify-center">
              <Globe size={18} />
            </div>
            <div className="flex flex-col">
              <span className="text-base font-bold text-foreground">Open Network Stream</span>
              <span className="text-[11px] text-muted-foreground">
                HLS, DASH, RTSP, Direct HTTP &amp; yt-dlp URLs
              </span>
            </div>
          </div>
          <button
            type="button"
            className="p-1.5 rounded-lg text-muted-foreground hover:text-foreground hover:bg-surface-elevated transition-colors cursor-pointer border-none bg-transparent"
            onClick={onClose}
            aria-label="Close"
          >
            <X size={16} />
          </button>
        </div>

        {/* URL Input + Paste Hint */}
        <div className="flex flex-col gap-2">
          <div className="flex items-center justify-between">
            <label htmlFor="open-url-input" className="text-xs font-medium text-muted-foreground">
              Stream or Video URL
            </label>
            <div className="flex items-center gap-2">
              {url.trim() && (
                <span
                  className={`text-[10px] font-mono font-semibold px-2 py-0.5 rounded-full border ${
                    protocolInfo.valid
                      ? 'bg-primary-container text-on-primary-container border-primary/25'
                      : 'bg-destructive/15 text-destructive border-destructive/30'
                  }`}
                >
                  {protocolInfo.badge}
                </span>
              )}
              {clipboardUrl && clipboardUrl !== url.trim() && (
                <button
                  type="button"
                  onClick={() => {
                    setUrl(clipboardUrl);
                    setErrorMsg(null);
                  }}
                  className="inline-flex items-center gap-1 text-[11px] font-medium px-2 py-0.5 rounded-md bg-surface-elevated hover:bg-surface-muted text-primary border border-border cursor-pointer transition-colors"
                  title={`Paste ${clipboardUrl}`}
                >
                  <ClipboardPaste size={12} />
                  <span>Paste</span>
                </button>
              )}
            </div>
          </div>

          <input
            ref={inputRef}
            id="open-url-input"
            type="text"
            className="w-full px-3.5 py-2.5 rounded-xl bg-surface-muted border border-border text-foreground text-sm font-mono outline-none focus:border-primary focus:ring-1 focus:ring-primary transition-colors"
            placeholder="https://example.com/stream.m3u8 or rtsp://..."
            value={url}
            onChange={(e) => {
              setUrl(e.target.value);
              if (errorMsg) setErrorMsg(null);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !isLoading) {
                e.preventDefault();
                handleSubmit();
              }
            }}
          />
        </div>

        {/* yt-dlp Quality & Status */}
        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-2">
            <label htmlFor="ytdl-quality-select" className="text-xs text-muted-foreground font-medium">
              Stream Quality:
            </label>
            <select
              id="ytdl-quality-select"
              value={ytdlFormat}
              onChange={(e) => setYtdlFormat(e.target.value)}
              className="px-2.5 py-1.5 rounded-lg bg-surface-muted border border-border text-foreground text-xs outline-none focus:border-primary cursor-pointer"
            >
              {YTDL_QUALITY_OPTIONS.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>
          </div>

          {ytdlpStatus && (
            <span
              className={`inline-flex items-center gap-1 text-[11px] px-2 py-0.5 rounded-full border ${
                ytdlpStatus.available
                  ? 'bg-emerald-500/10 text-emerald-400 border-emerald-500/25'
                  : 'bg-surface-muted text-muted-foreground border-border'
              }`}
              title={
                ytdlpStatus.available
                  ? `${ytdlpStatus.binary} ${ytdlpStatus.version ?? ''} detected on PATH`
                  : 'yt-dlp not found on PATH; direct HLS/DASH/RTSP/HTTP streams still work'
              }
            >
              {ytdlpStatus.available ? <CheckCircle2 size={12} /> : <Info size={12} />}
              <span>
                {ytdlpStatus.available ? `${ytdlpStatus.binary} ready` : 'yt-dlp not detected'}
              </span>
            </span>
          )}
        </div>

        {/* Collapsible Advanced Options */}
        <div className="flex flex-col gap-2">
          <button
            type="button"
            onClick={() => setShowAdvanced((prev) => !prev)}
            className="inline-flex items-center gap-1.5 text-xs font-medium text-muted-foreground hover:text-foreground bg-transparent border-none p-0 cursor-pointer w-fit"
          >
            {showAdvanced ? <ChevronUp size={14} /> : <ChevronDown size={14} />}
            <span>Advanced Options (Headers &amp; Title)</span>
          </button>

          {showAdvanced && (
            <div className="rounded-xl p-3.5 bg-surface-muted/70 border border-border flex flex-col gap-2.5">
              <div className="flex flex-col gap-1">
                <label htmlFor="stream-title-input" className="text-[11px] text-muted-foreground">
                  Display Title (optional)
                </label>
                <input
                  id="stream-title-input"
                  type="text"
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  placeholder="Custom stream title..."
                  className="w-full px-3 py-1.5 rounded-lg bg-surface border border-border text-foreground text-xs outline-none focus:border-primary"
                />
              </div>
              <div className="flex flex-col gap-1">
                <label htmlFor="stream-ua-input" className="text-[11px] text-muted-foreground">
                  User-Agent (optional)
                </label>
                <input
                  id="stream-ua-input"
                  type="text"
                  value={userAgent}
                  onChange={(e) => setUserAgent(e.target.value)}
                  placeholder="Mozilla/5.0 ..."
                  className="w-full px-3 py-1.5 rounded-lg bg-surface border border-border text-foreground text-xs font-mono outline-none focus:border-primary"
                />
              </div>
              <div className="flex flex-col gap-1">
                <label htmlFor="stream-ref-input" className="text-[11px] text-muted-foreground">
                  Referer (optional)
                </label>
                <input
                  id="stream-ref-input"
                  type="text"
                  value={referrer}
                  onChange={(e) => setReferrer(e.target.value)}
                  placeholder="https://example.com/"
                  className="w-full px-3 py-1.5 rounded-lg bg-surface border border-border text-foreground text-xs font-mono outline-none focus:border-primary"
                />
              </div>
            </div>
          )}
        </div>

        {/* Inline Error Banner */}
        {errorMsg && (
          <div
            className="px-3.5 py-2.5 rounded-xl bg-destructive/15 border border-destructive/30 text-destructive text-xs flex items-center gap-2"
            role="alert"
          >
            <AlertCircle size={15} className="shrink-0" />
            <span>{errorMsg}</span>
          </div>
        )}

        {/* Recent Streams Quick-Pick */}
        {recentStreams.length > 0 && (
          <div className="flex flex-col gap-2 pt-1">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-muted-foreground flex items-center gap-1.5">
                <Radio size={13} className="text-primary" />
                Recent Streams
              </span>
              <button
                type="button"
                onClick={onClearRecentStreams}
                className="text-[11px] text-muted-foreground hover:text-destructive bg-transparent border-none cursor-pointer"
              >
                Clear All
              </button>
            </div>
            <div className="flex flex-col gap-1.5 max-h-[160px] overflow-y-auto pr-1">
              {recentStreams.map((entry) => (
                <div
                  key={entry.url}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-xl bg-surface-muted/60 hover:bg-surface-elevated border border-border/70 cursor-pointer group transition-colors"
                  onClick={() => {
                    setUrl(entry.url);
                    setErrorMsg(null);
                    handleSubmit(entry.url);
                  }}
                >
                  <div className="flex flex-col min-w-0 flex-1">
                    <span className="text-xs font-medium text-foreground truncate" title={entry.url}>
                      {entry.title || entry.url}
                    </span>
                    <div className="flex items-center gap-2 text-[10px] text-muted-foreground">
                      <span className="font-mono text-primary">{entry.protocol}</span>
                      <span>&bull;</span>
                      <span className="truncate">{formatDate(entry.lastPlayed)}</span>
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onRemoveRecentStream(entry.url);
                    }}
                    className="p-1 rounded-md text-muted-foreground hover:text-destructive opacity-0 group-hover:opacity-100 transition-opacity bg-transparent border-none cursor-pointer"
                    title="Remove from history"
                    aria-label="Remove stream"
                  >
                    <Trash2 size={13} />
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Footer Actions */}
        <div className="flex items-center justify-end gap-2.5 pt-2 border-t border-border">
          <button
            type="button"
            className="px-4 py-2 rounded-xl bg-surface-elevated hover:bg-surface-muted text-foreground border border-border text-sm font-medium transition-colors cursor-pointer"
            onClick={onClose}
            disabled={isLoading}
          >
            Cancel
          </button>
          <button
            type="button"
            className="inline-flex items-center gap-2 px-5 py-2 rounded-xl bg-primary text-primary-foreground text-sm font-semibold shadow hover:scale-[1.02] active:scale-[0.98] transition-transform cursor-pointer border-none disabled:opacity-40 disabled:cursor-not-allowed"
            disabled={!url.trim() || isLoading}
            onClick={() => handleSubmit()}
          >
            {isLoading ? (
              <>
                <div className="w-4 h-4 rounded-full border-2 border-primary-foreground/30 border-t-primary-foreground animate-spin" />
                <span>Connecting...</span>
              </>
            ) : (
              <>
                <Play size={15} />
                <span>Play Stream</span>
              </>
            )}
          </button>
        </div>
      </div>
    </div>
  );
};
