using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace SelfRemote.Shared;

/// <summary>
/// Thread-safe managed wrapper around Rust <c>SelfRemoteRuntime*</c>, keeping static unmanaged callback delegates
/// and a <see cref="GCHandle"/> alive for the entire lifetime of the runtime.
/// </summary>
public sealed unsafe partial class SelfRemoteBridge : IDisposable
{
    private static readonly JsonSerializerOptions WireJsonOptions = new()
    {
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull
    };
    private static readonly SelfRemoteNativeMethods.ControlCallback StaticControlCb = OnControlTrampoline;
    private static readonly SelfRemoteNativeMethods.VideoCallback StaticVideoCb = OnVideoTrampoline;
    private static readonly SelfRemoteNativeMethods.AudioCallback StaticAudioCb = OnAudioTrampoline;
    private static readonly SelfRemoteNativeMethods.StatusCallback StaticStatusCb = OnStatusTrampoline;
    private static readonly SelfRemoteNativeMethods.StatusCallback StaticProbeCb = OnProbeTrampoline;
    private static readonly SelfRemoteNativeMethods.StatusCallback StaticDiagProgressCb = OnDiagProgressTrampoline;
    private static readonly SelfRemoteNativeMethods.StatusCallback StaticDiagResultCb = OnDiagResultTrampoline;

    private IntPtr _runtime;
    private GCHandle _selfHandle;
    private bool _disposed;

    public Action<ControlEventMessage>? OnControlEvent { get; set; }
    public Action<EncodedVideoPacket>? OnVideoFrame { get; set; }
    public Action<EncodedAudioPacket>? OnAudioFrame { get; set; }
    public Action<string>? OnStatus { get; set; }
    public Action<List<DeviceProbeResultModel>>? OnProbeResults { get; set; }
    public Action<string>? OnDiagProgress { get; set; }
    public Action<LinkDiagReportModel>? OnDiagResult { get; set; }

    public SelfRemoteBridge(string? deviceName = null, string? configDir = null, string? returnSecret = null)
    {
        var name = string.IsNullOrWhiteSpace(deviceName) ? Environment.MachineName : deviceName.Trim();
        if (string.IsNullOrWhiteSpace(name))
            name = "Windows-PC";

        _selfHandle = GCHandle.Alloc(this, GCHandleType.Normal);

#if HELP_PROGRAM
        _runtime = CreateHelpRuntime(returnSecret);
#else
        var nameBytes = ToNullTerminatedUtf8(name);
        fixed (byte* pName = nameBytes)
        {
            if (!string.IsNullOrWhiteSpace(configDir))
            {
                var dirBytes = ToNullTerminatedUtf8(configDir.Trim());
                fixed (byte* pDir = dirBytes)
                {
                    _runtime = SelfRemoteNativeMethods.selfremote_runtime_create_with_dir(pName, pDir);
                }
            }
            else
            {
                _runtime = SelfRemoteNativeMethods.selfremote_runtime_create(pName);
            }
        }
#endif

        if (_runtime == IntPtr.Zero)
        {
            if (_selfHandle.IsAllocated)
                _selfHandle.Free();
            throw new InvalidOperationException("Failed to create SelfRemoteRuntime (selfremote_core.dll).");
        }

        SelfRemoteNativeMethods.selfremote_set_audio_callback(_runtime, StaticAudioCb, GCHandle.ToIntPtr(_selfHandle));
    }

    public static void SetGlobalAppDirs(string? configDir, string? cacheDir)
    {
        var cfgBytes = string.IsNullOrWhiteSpace(configDir) ? null : ToNullTerminatedUtf8(configDir.Trim());
        var cacheBytes = string.IsNullOrWhiteSpace(cacheDir) ? null : ToNullTerminatedUtf8(cacheDir.Trim());
        fixed (byte* pCfg = cfgBytes)
        fixed (byte* pCache = cacheBytes)
        {
            SelfRemoteNativeMethods.selfremote_set_app_dirs(pCfg, pCache);
        }
    }

    public (ushort BoundPort, string Pin)? StartHost(ushort port = 39481, string? preferredPin = null)
    {
        if (_disposed || _runtime == IntPtr.Zero) return null;

        var pinBuf = new byte[48];
        if (!string.IsNullOrWhiteSpace(preferredPin))
        {
            var utf8 = Encoding.UTF8.GetBytes(preferredPin.Trim());
            var len = Math.Min(utf8.Length, pinBuf.Length - 1);
            Array.Copy(utf8, pinBuf, len);
        }

        ushort bound;
        fixed (byte* pPin = pinBuf)
        {
            bound = SelfRemoteNativeMethods.selfremote_start_host(
                _runtime,
                port,
                pPin,
                (nuint)pinBuf.Length,
                StaticControlCb,
                StaticVideoCb,
                StaticStatusCb,
                GCHandle.ToIntPtr(_selfHandle)
            );
        }

        if (bound == 0) return null;
        int actualLen = Array.IndexOf(pinBuf, (byte)0);
        if (actualLen < 0) actualLen = pinBuf.Length;
        string pin = Encoding.UTF8.GetString(pinBuf, 0, actualLen);
        return (bound, pin);
    }

    public void StartDiscovery()
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_start_discovery(_runtime);
    }

    public List<DiscoveredPeer> ListPeers()
    {
        if (_disposed || _runtime == IntPtr.Zero) return new();
        IntPtr ptr = SelfRemoteNativeMethods.selfremote_list_peers_json(_runtime);
        if (ptr == IntPtr.Zero) return new();
        try
        {
            string json = Marshal.PtrToStringUTF8(ptr) ?? "[]";
            return JsonSerializer.Deserialize<List<DiscoveredPeer>>(json) ?? new();
        }
        catch
        {
            return new();
        }
        finally
        {
            SelfRemoteNativeMethods.selfremote_free_string(ptr);
        }
    }

    public bool ConnectClient(string hostIp, ushort port, string pin)
    {
        if (_disposed || _runtime == IntPtr.Zero) return false;
        var ipBytes = ToNullTerminatedUtf8(hostIp);
        var pinBytes = ToNullTerminatedUtf8(pin);
        fixed (byte* pIp = ipBytes)
        fixed (byte* pPin = pinBytes)
        {
            int rc = SelfRemoteNativeMethods.selfremote_connect_client(
                _runtime,
                pIp,
                port,
                pPin,
                StaticControlCb,
                StaticVideoCb,
                StaticStatusCb,
                GCHandle.ToIntPtr(_selfHandle)
            );
            return rc == 0;
        }
    }

    public bool ConnectSmart(string target, ushort defaultPort, string pin)
    {
        if (_disposed || _runtime == IntPtr.Zero) return false;
        var targetBytes = ToNullTerminatedUtf8(target);
        var pinBytes = ToNullTerminatedUtf8(pin);
        fixed (byte* pTarget = targetBytes)
        fixed (byte* pPin = pinBytes)
        {
            int rc = SelfRemoteNativeMethods.selfremote_connect_smart(
                _runtime,
                pTarget,
                defaultPort,
                pPin,
                StaticControlCb,
                StaticVideoCb,
                StaticStatusCb,
                GCHandle.ToIntPtr(_selfHandle)
            );
            return rc == 0;
        }
    }

    public int EnrollAdmin(string rootFile) => SelfRemoteNativeMethods.selfremote_admin_enroll(_runtime, rootFile);

    public IdentitySnapshotModel? GetIdentitySnapshot()
    {
        if (_disposed || _runtime == IntPtr.Zero) return null;
        IntPtr ptr = SelfRemoteNativeMethods.selfremote_get_identity_json(_runtime);
        if (ptr == IntPtr.Zero) return null;
        try
        {
            string json = Marshal.PtrToStringUTF8(ptr) ?? "{}";
            return JsonSerializer.Deserialize<IdentitySnapshotModel>(json);
        }
        catch
        {
            return null;
        }
        finally
        {
            SelfRemoteNativeMethods.selfremote_free_string(ptr);
        }
    }

    public bool SetWanConfig(WanConfigModel config)
    {
        if (_disposed || _runtime == IntPtr.Zero) return false;
        string json = JsonSerializer.Serialize(config, WireJsonOptions);
        var bytes = ToNullTerminatedUtf8(json);
        fixed (byte* p = bytes)
        {
            return SelfRemoteNativeMethods.selfremote_set_wan_config_json(_runtime, p) == 0;
        }
    }

    public bool RemoveTrustedPeer(string deviceId)
    {
        if (_disposed || _runtime == IntPtr.Zero || string.IsNullOrEmpty(deviceId)) return false;
        var bytes = ToNullTerminatedUtf8(deviceId);
        fixed (byte* p = bytes)
        {
            return SelfRemoteNativeMethods.selfremote_remove_trusted_peer(_runtime, p) == 0;
        }
    }

    public bool SetRequirePinAlways(bool requirePinAlways)
    {
        if (_disposed || _runtime == IntPtr.Zero) return false;
        return SelfRemoteNativeMethods.selfremote_set_require_pin_always(_runtime, requirePinAlways) == 0;
    }

    public int RevokeAllInboundTrust()
    {
        if (_disposed || _runtime == IntPtr.Zero) return -1;
        return SelfRemoteNativeMethods.selfremote_revoke_all_inbound_trust(_runtime);
    }

    public bool SetClientNoTrust(bool noTrust)
    {
        if (_disposed || _runtime == IntPtr.Zero) return false;
        return SelfRemoteNativeMethods.selfremote_set_client_no_trust(_runtime, noTrust) == 0;
    }

    public string GenerateAccessCode(bool strongAlphanumeric)
    {
        IntPtr ptr = SelfRemoteNativeMethods.selfremote_generate_access_code(strongAlphanumeric);
        if (ptr == IntPtr.Zero)
            return Random.Shared.Next(0, 1_000_000).ToString("D6");
        try
        {
            return Marshal.PtrToStringUTF8(ptr) ?? Random.Shared.Next(0, 1_000_000).ToString("D6");
        }
        finally
        {
            SelfRemoteNativeMethods.selfremote_free_string(ptr);
        }
    }

    public void ProbeDevicesOnline(IReadOnlyCollection<DeviceProbeQueryModel> queries)
    {
        if (_disposed || _runtime == IntPtr.Zero || queries.Count == 0) return;
        string json = JsonSerializer.Serialize(queries, WireJsonOptions);
        var bytes = ToNullTerminatedUtf8(json);
        fixed (byte* p = bytes)
        {
            SelfRemoteNativeMethods.selfremote_probe_devices_online(
                _runtime,
                p,
                StaticProbeCb,
                GCHandle.ToIntPtr(_selfHandle)
            );
        }
    }

    public void Disconnect()
    {
        if (!_disposed && _runtime != IntPtr.Zero)
            SelfRemoteNativeMethods.selfremote_disconnect(_runtime);
    }

    public void UpdateHostDiagState(
        uint activeStreams,
        uint targetFps,
        bool dynamicResEnabled,
        bool hasScreenPermission = true,
        bool hasInputPermission = true
    )
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_update_host_diag_state(
            _runtime,
            activeStreams,
            targetFps,
            dynamicResEnabled,
            hasScreenPermission,
            hasInputPermission
        );
    }

    public void CancelDiagnosis()
    {
        if (!_disposed && _runtime != IntPtr.Zero)
            SelfRemoteNativeMethods.selfremote_cancel_diagnosis(_runtime);
    }

    public bool DiagnoseActiveSession(Action<string> onProgress, Action<LinkDiagReportModel> onResult)
    {
        if (_disposed || _runtime == IntPtr.Zero) return false;
        OnDiagProgress = onProgress;
        OnDiagResult = onResult;
        int rc = SelfRemoteNativeMethods.selfremote_diagnose_active_session(
            _runtime,
            StaticDiagProgressCb,
            StaticDiagResultCb,
            GCHandle.ToIntPtr(_selfHandle)
        );
        return rc == 0;
    }

    public bool DiagnoseTarget(
        string target,
        ushort defaultPort,
        string pin,
        Action<string> onProgress,
        Action<LinkDiagReportModel> onResult
    )
    {
        if (_disposed || _runtime == IntPtr.Zero) return false;
        OnDiagProgress = onProgress;
        OnDiagResult = onResult;
        var targetBytes = ToNullTerminatedUtf8(target);
        var pinBytes = ToNullTerminatedUtf8(pin);
        fixed (byte* pTarget = targetBytes)
        fixed (byte* pPin = pinBytes)
        {
            int rc = SelfRemoteNativeMethods.selfremote_diagnose_target(
                _runtime,
                pTarget,
                defaultPort,
                pPin,
                StaticDiagProgressCb,
                StaticDiagResultCb,
                GCHandle.ToIntPtr(_selfHandle)
            );
            return rc == 0;
        }
    }

    public void StopHost()
    {
        if (!_disposed && _runtime != IntPtr.Zero)
            SelfRemoteNativeMethods.selfremote_stop_host(_runtime);
    }

    public void SendVideoFrame(
        byte codec,
        byte flags,
        uint windowId,
        ulong timestampUs,
        ushort width,
        ushort height,
        ReadOnlySpan<byte> data
    )
    {
        if (_disposed || _runtime == IntPtr.Zero || data.IsEmpty) return;
        fixed (byte* pData = data)
        {
            SelfRemoteNativeMethods.selfremote_send_video_frame(
                _runtime,
                codec,
                flags,
                windowId,
                timestampUs,
                width,
                height,
                pData,
                (nuint)data.Length
            );
        }
    }

    public void SendAudioFrame(
        byte codec,
        byte flags,
        byte channels,
        uint sampleRate,
        ulong timestampUs,
        ReadOnlySpan<byte> data
    )
    {
        if (_disposed || _runtime == IntPtr.Zero || data.IsEmpty) return;
        fixed (byte* pData = data)
        {
            SelfRemoteNativeMethods.selfremote_send_audio_frame(
                _runtime,
                codec,
                flags,
                channels,
                sampleRate,
                timestampUs,
                pData,
                (nuint)data.Length
            );
        }
    }

    /// False when the line is full: late speech is worth nothing.
    public unsafe bool SendVoice(ReadOnlySpan<byte> data)
    {
        if (_disposed || _runtime == IntPtr.Zero || data.IsEmpty) return false;
        fixed (byte* start = data)
            return SelfRemoteNativeMethods.selfremote_send_voice(_runtime, start, (UIntPtr)data.Length) == 0;
    }

    /// 1 = this computer can talk, 2 = and its microphone is on.
    public void SetVoiceState(uint state)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_set_voice_state(_runtime, state);
    }

    public void SendAudioControl(bool enabled, bool muteHost)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_send_audio_control(_runtime, enabled, muteHost);
    }

    public void SendStreamQuality(
        uint qualityMode = 0,
        uint maxLongEdge = 0,
        uint maxFps = 0,
        uint maxBitrateKbps = 0,
        bool preferHevc = false,
        bool hevcUnsupported = false
    )
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        int rc = SelfRemoteNativeMethods.selfremote_send_stream_quality(
            _runtime,
            qualityMode,
            maxLongEdge,
            maxFps,
            maxBitrateKbps,
            preferHevc && !hevcUnsupported,
            hevcUnsupported
        );
        SelfRemoteLogger.Shared.Debug(
            "CLIENT",
            $"stream_quality mode={qualityMode} maxLongEdge={maxLongEdge} maxFps={maxFps} preferHevc={preferHevc} hevcUnsupported={hevcUnsupported} rc={rc}"
        );
    }

    public void SendMouse(
        uint windowId,
        float x,
        float y,
        byte type,
        uint button = 0,
        uint clickCount = 1,
        uint modifiers = 0
    )
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_send_mouse_event(_runtime, windowId, x, y, type, button, clickCount, modifiers);
    }

    public void SendScroll(
        uint windowId,
        float x,
        float y,
        float deltaX,
        float deltaY,
        bool isContinuous,
        uint modifiers
    )
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_send_scroll_event(_runtime, windowId, x, y, deltaX, deltaY, isContinuous, modifiers);
    }

    public void SendKey(uint windowId, uint keyCode, bool isDown, bool isRepeat, uint modifiers)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_send_key_event(_runtime, windowId, keyCode, isDown, isRepeat, modifiers);
    }

    public void SendTextCommit(uint windowId, string text)
    {
        if (_disposed || _runtime == IntPtr.Zero || string.IsNullOrEmpty(text)) return;
        var bytes = ToNullTerminatedUtf8(text);
        fixed (byte* p = bytes)
        {
            SelfRemoteNativeMethods.selfremote_send_text_commit(_runtime, windowId, p);
        }
    }

    public void RequestKeyframe(uint windowId)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_request_keyframe(_runtime, windowId);
    }

    public void SendResizeWindow(uint windowId, float width, float height)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_send_resize_window(_runtime, windowId, width, height);
    }

    private bool IsUsable => !_disposed && _runtime != IntPtr.Zero;

    public void FileRequest(string json)
    {
        if (IsUsable) SelfRemoteNativeMethods.selfremote_fs_request_json(_runtime, json);
    }

    public void FileUpload(string transferId, string localPath, string remotePath)
    {
        if (IsUsable) SelfRemoteNativeMethods.selfremote_fs_upload_file(_runtime, transferId, localPath, remotePath, 0);
    }

    public void FileDownload(ulong requestId, string transferId, string remotePath, string localPath)
    {
        if (IsUsable) SelfRemoteNativeMethods.selfremote_fs_download_file(_runtime, requestId, transferId, remotePath, localPath, 0);
    }

    public void FileCancel(string transferId)
    {
        if (IsUsable) SelfRemoteNativeMethods.selfremote_fs_cancel_transfer(_runtime, transferId);
    }

    public void TerminalOpen(uint id, int cols, int rows)
    {
        if (IsUsable) SelfRemoteNativeMethods.selfremote_term_open(_runtime, id, (uint)cols, (uint)rows, null, null);
    }

    public void TerminalWrite(uint id, byte[] data)
    {
        if (IsUsable) SelfRemoteNativeMethods.selfremote_term_write(_runtime, id, data, (nuint)data.Length);
    }

    public void TerminalResize(uint id, int cols, int rows)
    {
        if (IsUsable) SelfRemoteNativeMethods.selfremote_term_resize(_runtime, id, (uint)cols, (uint)rows);
    }

    public void TerminalClose(uint id)
    {
        if (IsUsable) SelfRemoteNativeMethods.selfremote_term_close(_runtime, id);
    }

    public void TerminalCredit(uint id, uint bytes)
    {
        if (IsUsable) SelfRemoteNativeMethods.selfremote_term_send_credit(_runtime, id, bytes);
    }

    public void SendClipboardText(string hash, string text)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        var hBytes = ToNullTerminatedUtf8(hash);
        var tBytes = ToNullTerminatedUtf8(text);
        fixed (byte* pH = hBytes)
        fixed (byte* pT = tBytes)
        {
            SelfRemoteNativeMethods.selfremote_send_clipboard_text(_runtime, pH, pT);
        }
    }

    public void SendClipboardImage(string hash, string mimeType, byte[] data)
    {
        if (_disposed || _runtime == IntPtr.Zero || data.Length == 0) return;
        var hBytes = ToNullTerminatedUtf8(hash);
        var mBytes = ToNullTerminatedUtf8(mimeType);
        fixed (byte* pH = hBytes)
        fixed (byte* pM = mBytes)
        fixed (byte* pD = data)
        {
            SelfRemoteNativeMethods.selfremote_send_clipboard_image(_runtime, pH, pM, pD, (nuint)data.Length);
        }
    }

    public void SendNotification(string bundleId, string title, string subtitle, string body, ulong? timestampMs = null)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        ulong ts = timestampMs ?? (ulong)DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        var bBid = ToNullTerminatedUtf8(bundleId);
        var bTitle = ToNullTerminatedUtf8(title);
        var bSub = ToNullTerminatedUtf8(subtitle);
        var bBody = ToNullTerminatedUtf8(body);
        fixed (byte* pBid = bBid)
        fixed (byte* pTitle = bTitle)
        fixed (byte* pSub = bSub)
        fixed (byte* pBody = bBody)
        {
            SelfRemoteNativeMethods.selfremote_send_notification(_runtime, pBid, pTitle, pSub, pBody, ts);
        }
    }

    public void SendBadgeUpdate(string bundleId, string badgeText)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        var bBid = ToNullTerminatedUtf8(bundleId);
        var bBadge = ToNullTerminatedUtf8(badgeText);
        fixed (byte* pBid = bBid)
        fixed (byte* pBadge = bBadge)
        {
            SelfRemoteNativeMethods.selfremote_send_badge_update(_runtime, pBid, pBadge);
        }
    }

    public void SendFileBlob(uint windowId, float x, float y, string localFilePath)
    {
        if (_disposed || _runtime == IntPtr.Zero || string.IsNullOrWhiteSpace(localFilePath)) return;
        var blobId = Guid.NewGuid().ToString("N");
        var fileName = System.IO.Path.GetFileName(localFilePath);
        var bBlob = ToNullTerminatedUtf8(blobId);
        var bName = ToNullTerminatedUtf8(fileName);
        var bPath = ToNullTerminatedUtf8(localFilePath);
        fixed (byte* pBlob = bBlob)
        fixed (byte* pName = bName)
        fixed (byte* pPath = bPath)
        {
            SelfRemoteNativeMethods.selfremote_send_file_blob(_runtime, windowId, x, y, pBlob, pName, pPath);
        }
    }

    public void SendCursorUpdate(string kind)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        var bKind = ToNullTerminatedUtf8(kind);
        fixed (byte* p = bKind)
        {
            SelfRemoteNativeMethods.selfremote_send_cursor_update(_runtime, p, null, 0, 0, 0);
        }
    }

    public void SendWindowTopology(IReadOnlyList<WindowTopologyItem> items)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        string json = JsonSerializer.Serialize(items, WireJsonOptions);
        var bytes = ToNullTerminatedUtf8(json);
        fixed (byte* p = bytes)
        {
            int rc = SelfRemoteNativeMethods.selfremote_send_window_topology_json(_runtime, p);
            if (rc != 0)
            {
                SelfRemoteLogger.Shared.Warn("TOPO", $"selfremote_send_window_topology_json returned {rc} (count={items.Count})");
            }
        }
    }

    public void RequestAppList(bool includeInstalled = false)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_request_app_list_ex(_runtime, includeInstalled);
    }

    public void SendAppList(IReadOnlyList<RemoteAppSummary> apps)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        string json = JsonSerializer.Serialize(apps, WireJsonOptions);
        var bytes = ToNullTerminatedUtf8(json);
        fixed (byte* p = bytes)
        {
            int rc = SelfRemoteNativeMethods.selfremote_send_app_list_json(_runtime, p);
            if (rc != 0)
            {
                SelfRemoteLogger.Shared.Warn("HOST", $"selfremote_send_app_list_json returned {rc} (count={apps.Count})");
            }
        }
    }

    public void StartRemoteSession(string bundleId, uint windowId = 0)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        var bytes = ToNullTerminatedUtf8(bundleId);
        fixed (byte* p = bytes)
        {
            SelfRemoteNativeMethods.selfremote_start_remote_session(_runtime, p, windowId);
        }
    }

    public void StopRemoteSession(uint windowId)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_stop_remote_session(_runtime, windowId);
    }

    public void SendHostScreenPowerRequest(bool screenOff)
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        SelfRemoteNativeMethods.selfremote_send_host_screen_power_req(_runtime, screenOff);
    }

    public void SendHostScreenPowerState(
        bool supported,
        bool allowedByHost,
        bool physicalLan,
        bool screenOffActive,
        string statusHint = ""
    )
    {
        if (_disposed || _runtime == IntPtr.Zero) return;
        var bytes = ToNullTerminatedUtf8(statusHint ?? "");
        fixed (byte* p = bytes)
        {
            SelfRemoteNativeMethods.selfremote_send_host_screen_power_state(
                _runtime,
                supported,
                allowedByHost,
                physicalLan,
                screenOffActive,
                p
            );
        }
    }

    public static void CancelIncomingBlob(string blobId)
    {
        if (string.IsNullOrWhiteSpace(blobId)) return;
        var bytes = ToNullTerminatedUtf8(blobId.Trim());
        fixed (byte* p = bytes)
        {
            SelfRemoteNativeMethods.selfremote_cancel_file_blob(p);
        }
    }

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;
        var rt = Interlocked.Exchange(ref _runtime, IntPtr.Zero);
        if (rt != IntPtr.Zero)
        {
            SelfRemoteNativeMethods.selfremote_set_audio_callback(rt, null, IntPtr.Zero);
            SelfRemoteNativeMethods.selfremote_disconnect(rt);
            SelfRemoteNativeMethods.selfremote_stop_host(rt);
            SelfRemoteNativeMethods.selfremote_runtime_destroy(rt);
        }
        if (_selfHandle.IsAllocated)
        {
            _selfHandle.Free();
        }
    }

    private static byte[] ToNullTerminatedUtf8(string s)
    {
        int len = Encoding.UTF8.GetByteCount(s);
        var buf = new byte[len + 1];
        Encoding.UTF8.GetBytes(s, 0, s.Length, buf, 0);
        return buf;
    }

    private static SelfRemoteBridge? ResolveBridge(IntPtr ctx)
    {
        if (ctx == IntPtr.Zero) return null;
        try
        {
            var handle = GCHandle.FromIntPtr(ctx);
            return handle.Target as SelfRemoteBridge;
        }
        catch
        {
            return null;
        }
    }

    private static void OnControlTrampoline(IntPtr userCtx, IntPtr eventJsonUtf8)
    {
        var bridge = ResolveBridge(userCtx);
        if (bridge is null || bridge._disposed || eventJsonUtf8 == IntPtr.Zero) return;
        try
        {
            string? json = Marshal.PtrToStringUTF8(eventJsonUtf8);
            if (string.IsNullOrEmpty(json)) return;
            var msg = JsonSerializer.Deserialize<ControlEventMessage>(json);
            if (msg != null)
                bridge.OnControlEvent?.Invoke(msg);
        }
        catch
        {
            // Ignore malformed control frame
        }
    }

    private static void OnVideoTrampoline(
        IntPtr userCtx,
        byte codec,
        byte flags,
        uint windowId,
        ulong timestampUs,
        ushort width,
        ushort height,
        IntPtr dataPtr,
        nuint dataLen
    )
    {
        var bridge = ResolveBridge(userCtx);
        if (bridge is null || bridge._disposed || dataPtr == IntPtr.Zero || dataLen == 0) return;
        try
        {
            var buf = new byte[(int)dataLen];
            Marshal.Copy(dataPtr, buf, 0, (int)dataLen);
            var pkt = new EncodedVideoPacket
            {
                Codec = codec,
                Flags = flags,
                WindowId = windowId,
                TimestampUs = timestampUs,
                Width = width,
                Height = height,
                Data = buf
            };
            bridge.OnVideoFrame?.Invoke(pkt);
        }
        catch
        {
            // Ignore video callback error
        }
    }

    private static void OnAudioTrampoline(
        IntPtr userCtx,
        byte codec,
        byte flags,
        byte channels,
        uint sampleRate,
        ulong timestampUs,
        IntPtr dataPtr,
        nuint dataLen
    )
    {
        var bridge = ResolveBridge(userCtx);
        if (bridge is null || bridge._disposed || dataPtr == IntPtr.Zero || dataLen == 0) return;
        try
        {
            var buf = new byte[(int)dataLen];
            Marshal.Copy(dataPtr, buf, 0, (int)dataLen);
            var pkt = new EncodedAudioPacket
            {
                Codec = codec,
                Flags = flags,
                Channels = channels,
                SampleRate = sampleRate,
                TimestampUs = timestampUs,
                Data = buf
            };
            bridge.OnAudioFrame?.Invoke(pkt);
        }
        catch
        {
        }
    }

    private static void OnStatusTrampoline(IntPtr userCtx, IntPtr statusUtf8)
    {
        var bridge = ResolveBridge(userCtx);
        if (bridge is null || bridge._disposed || statusUtf8 == IntPtr.Zero) return;
        try
        {
            string? status = Marshal.PtrToStringUTF8(statusUtf8);
            if (!string.IsNullOrEmpty(status))
                bridge.OnStatus?.Invoke(status);
        }
        catch
        {
        }
    }

    private static void OnProbeTrampoline(IntPtr userCtx, IntPtr jsonUtf8)
    {
        var bridge = ResolveBridge(userCtx);
        if (bridge is null || bridge._disposed || jsonUtf8 == IntPtr.Zero) return;
        try
        {
            string? json = Marshal.PtrToStringUTF8(jsonUtf8);
            if (string.IsNullOrEmpty(json)) return;
            var items = JsonSerializer.Deserialize<List<DeviceProbeResultModel>>(json);
            if (items != null)
                bridge.OnProbeResults?.Invoke(items);
        }
        catch
        {
        }
    }

    private static void OnDiagProgressTrampoline(IntPtr userCtx, IntPtr statusUtf8)
    {
        var bridge = ResolveBridge(userCtx);
        if (bridge is null || bridge._disposed || statusUtf8 == IntPtr.Zero) return;
        try
        {
            string? status = Marshal.PtrToStringUTF8(statusUtf8);
            if (!string.IsNullOrEmpty(status))
                bridge.OnDiagProgress?.Invoke(status);
        }
        catch
        {
        }
    }

    private static void OnDiagResultTrampoline(IntPtr userCtx, IntPtr jsonUtf8)
    {
        var bridge = ResolveBridge(userCtx);
        if (bridge is null || bridge._disposed || jsonUtf8 == IntPtr.Zero) return;
        try
        {
            string? json = Marshal.PtrToStringUTF8(jsonUtf8);
            if (string.IsNullOrEmpty(json)) return;
            var rep = JsonSerializer.Deserialize<LinkDiagReportModel>(json);
            if (rep != null)
                bridge.OnDiagResult?.Invoke(rep);
        }
        catch
        {
        }
    }
}
