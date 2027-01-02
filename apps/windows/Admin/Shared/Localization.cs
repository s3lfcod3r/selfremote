using System.Globalization;
using System.Windows;

namespace SelfRemote.Shared;

public enum AppLanguage
{
    System = 0,
    En = 1,
    De = 2,
    Fr = 3,
    It = 4,
    Es = 5,
    Pt = 6,
    Nl = 7,
    Pl = 8,
    Cs = 9,
    Da = 10,
    Sv = 11,
    Fi = 12
}

public static class AppLanguageExtensions
{
    public static string ToCode(this AppLanguage lang) => lang.ToString().ToLowerInvariant();

    public static string GetDisplayName(this AppLanguage lang) => lang switch
    {
        AppLanguage.En => "English",
        AppLanguage.De => "Deutsch",
        AppLanguage.Fr => "Français",
        AppLanguage.It => "Italiano",
        AppLanguage.Es => "Español",
        AppLanguage.Pt => "Português",
        AppLanguage.Nl => "Nederlands",
        AppLanguage.Pl => "Polski",
        AppLanguage.Cs => "Čeština",
        AppLanguage.Da => "Dansk",
        AppLanguage.Sv => "Svenska",
        AppLanguage.Fi => "Suomi",
        _ => L10n.T("lang.follow_system")
    };

    public static AppLanguage FromCode(string? raw)
    {
        string code = (raw ?? "").Trim().ToLowerInvariant();
        return Enum.GetValues<AppLanguage>().FirstOrDefault(lang => lang.ToCode() == code);
    }
}

public static class L10n
{
    private static readonly object SyncLock = new();
    private static AppLanguage _selection = AppLanguage.System;
    private static string _current = Languages.System;
    private static ResourceDictionary? _activeResourceDict;

    public static AppLanguage Selection
    {
        get { lock (SyncLock) return _selection; }
    }

    /// Two letters, "en" where the language of Windows does not exist here.
    public static string Current
    {
        get { lock (SyncLock) return _current; }
    }

    public static event Action? LanguageChanged;

    private static string Resolve(AppLanguage selection)
        => selection == AppLanguage.System ? Languages.System : selection.ToCode();

    private static readonly Dictionary<string, Dictionary<string, string>> ExtraTables = [];

    /// All texts of one language by their key, nothing for English.
    private static Dictionary<string, string>? GetExtraTable(string lang)
    {
        if (lang == "en") return null;
        if (lang == "de") return L10nStrings_de.Map;
        lock (ExtraTables)
        {
            if (!ExtraTables.TryGetValue(lang, out var table))
            {
                table = new Dictionary<string, string>(StringComparer.Ordinal);
                foreach (var (key, german) in L10nStrings_de.Map)
                {
                    string? text = Strings.TryGetValue(key, out var english) ? Languages.Pick(lang, german, english) : Languages.FromGerman(lang, german);
                    if (text is not null) table[key] = text;
                }
                ExtraTables[lang] = table;
            }
            return table;
        }
    }

    public static void Initialize(string? savedCode)
    {
        var sel = AppLanguageExtensions.FromCode(savedCode);
        lock (SyncLock)
        {
            _selection = sel;
            _current = Resolve(sel);
        }
        ApplyToApplicationResources();
    }

    public static void SetSelection(AppLanguage lang)
    {
        bool changed;
        lock (SyncLock)
        {
            var nextResolved = Resolve(lang);
            changed = _selection != lang || _current != nextResolved;
            _selection = lang;
            _current = nextResolved;
        }
        ApplyToApplicationResources();
        if (changed)
            LanguageChanged?.Invoke();
    }

    public static void ApplyToApplicationResources()
    {
        var app = System.Windows.Application.Current;
        if (app == null) return;

        void DoApply()
        {
            var dict = new ResourceDictionary();
            var lang = Current;
            var extra = GetExtraTable(lang);
            foreach (var kv in Strings)
            {
                string val = extra != null && extra.TryGetValue(kv.Key, out var extraVal) ? extraVal : kv.Value;
                dict["L_" + kv.Key.Replace('.', '_')] = val;
            }

            var merged = app.Resources.MergedDictionaries;
            if (_activeResourceDict != null)
                merged.Remove(_activeResourceDict);
            merged.Add(dict);
            _activeResourceDict = dict;
        }

        if (app.Dispatcher.CheckAccess())
            DoApply();
        else
            app.Dispatcher.Invoke(DoApply);
    }

    /// Key names as printed on the keyboard of the chosen language.
    public static string KeyNames(string text)
    {
        var (ctrl, del, shift) = Current switch
        {
            "de" => ("Strg", "Entf", "Umschalt"),
            "fr" => ("Ctrl", "Suppr", "Maj"),
            "it" => ("Ctrl", "Canc", "Maiusc"),
            "es" => ("Ctrl", "Supr", "Mayús"),
            "da" or "sv" => ("Ctrl", "Delete", "Skift"),
            "fi" => ("Ctrl", "Delete", "Vaihto"),
            _ => ("Ctrl", "Del", "Shift")
        };
        return text.Replace("Ctrl", ctrl).Replace("+ Del ", $"+ {del} ").Replace("Shift", shift);
    }

    public static string T(string key)
    {
        var lang = Current;
        var extra = GetExtraTable(lang);
        if (extra != null && extra.TryGetValue(key, out var extraVal))
            return extraVal;
        return Strings.GetValueOrDefault(key, key);
    }

    public static string F(string key, params object[] args)
    {
        string tpl = T(key);
        if (args.Length == 0) return tpl;
        try
        {
            return string.Format(CultureInfo.InvariantCulture, tpl, args);
        }
        catch
        {
            return tpl;
        }
    }

    public static string DisplayGroupTag(string canonical) => canonical switch
    {
        "常用" => T("group.frequent"),
        "办公" => T("group.work"),
        "家里" => T("group.home"),
        "服务器" => T("group.server"),
        _ => canonical
    };

    public static string CanonicalGroupTag(string display)
    {
        string trimmed = (display ?? "").Trim();
        if (string.IsNullOrEmpty(trimmed)) return "常用";
        if (trimmed is "常用" or "Frequent" or "Häufig") return "常用";
        if (trimmed is "办公" or "Work" or "Büro") return "办公";
        if (trimmed is "家里" or "Home" or "Zuhause") return "家里";
        if (trimmed is "服务器" or "Server") return "服务器";
        return trimmed;
    }

    public static bool IsIdleReadyText(string? text)
        => text is "就绪" or "Ready" or "Bereit";

    private static readonly Dictionary<string, string> CoreExactKeyMap = new(StringComparer.Ordinal)
    {
        ["未启动"] = "core.exact.not_started",
        ["已停止"] = "core.exact.stopped",
        ["正在连接跨网打洞/中继网络..."] = "core.exact.connecting_wan",
        ["跨网就绪（寻址服务 + 中继在线）"] = "core.exact.wan_ready",
        ["寻址服务已注册（直连 IPv6/UDP 就绪）"] = "core.exact.coord_ready",
        ["跨网中继已就绪（未配寻址服，可复制连接串跨网直连）"] = "core.exact.relay_only",
        ["局域网 / IPv6 直连就绪"] = "core.exact.lan_ready",
        ["局域网直连未响应，正在自动切换跨网穿透通道..."] = "core.exact.lan_timeout",
        ["正在解析跨网连接串并提取候选路由..."] = "core.exact.parse_ticket",
        ["寻址服务未命中，正在使用本地缓存地址尝试重连..."] = "core.exact.coord_miss",
        ["未配置 9 位设备码寻址服务地址：请在「网络与日志」点击「使用公共服务域名」，或直接粘贴被控端复制的 openuu:// 跨网连接串"] = "core.exact.no_coord_desktop",
        ["正在准备对端公钥直连与加密中继路由..."] = "core.exact.prep_routes",
        ["正在初始化本机打洞组件并探测本地 NAT 公网映射..."] = "core.exact.init_nat",
        ["连接超时：双方中继或直连 UDP 不可达"] = "core.exact.timeout_udp",
        ["原连接串可能已变更，正在向寻址服务查询最新地址..."] = "core.exact.ticket_stale",
        ["已获取最新在线地址，正在初始化第 2 次穿透重连..."] = "core.exact.retry_2nd",
        ["检测到本机网络通道可能已失效，正在重建打洞组件并自动重试..."] = "core.exact.rebuild_net",
        ["重试连接超时（22s）：请检查双方网络/代理或自建中继连通性"] = "core.exact.retry_timeout",
        ["正在通过加密中继节点寻呼远端主机..."] = "core.exact.paging_relay",
        ["正在穿透双端路由器 NAT 防火墙，协商最优低延迟路径..."] = "core.exact.traversing_nat",
        ["直连打洞响应较慢，正在并行等待加密中继通道兜底握手（已用时 6s）..."] = "core.exact.slow_direct_6s",
        ["跨网链路延迟较高，仍在持续重试握手中（已用时 11s）..."] = "core.exact.high_latency_11s",
        ["仍在等待远端主机响应（16s / 22s 超时保护，请确认被控端在线）..."] = "core.exact.waiting_host_16s",
        ["直连握手超时，正在切换跨网穿透重试..."] = "core.exact.direct_timeout_retry",
        ["跨网握手超时：远端主机未响应身份认证"] = "core.exact.wan_handshake_timeout",
        ["连接超时：对方设备离线或中继/UDP 不可达"] = "core.exact.timeout_offline",
        ["握手超时：远端主机未响应身份认证"] = "core.exact.handshake_timeout",
        ["未配置设备码寻址服务器地址 (coord_url)"] = "core.exact.no_coord_url",
        ["未获取到有效的发布版本信息"] = "core.exact.no_valid_release",
        ["未获取到有效的测试版发布信息"] = "core.exact.no_valid_beta",
        ["已最小化"] = "core.exact.win_minimized",
        ["全屏"] = "core.exact.win_fullscreen",
        ["其他桌面"] = "core.exact.win_other_space",
        ["虚拟屏"] = "core.exact.win_virtual_display",
        ["外接屏"] = "core.exact.win_external_display"
    };

    private static string? TranslateCoreExtra(string raw, Dictionary<string, string> extra)
    {
        string TrFrag(string s) => s
            .Replace("设备代码不存在或访问密码错误", extra.GetValueOrDefault("core.frag.invalid_code_pin", "Invalid device code or access password"))
            .Replace("尝试次数过多，请稍后再试", extra.GetValueOrDefault("core.frag.rate_limited", "Too many attempts, please try again later"))
            .Replace("（无中继地址，候选直连IP=", extra.GetValueOrDefault("core.frag.no_relay_ips", " (no relay, direct IP candidates="))
            .Replace("（目标中继=", extra.GetValueOrDefault("core.frag.target_relay", " (relay="))
            .Replace("，候选直连IP=", extra.GetValueOrDefault("core.frag.direct_ips", ", direct IP candidates="))
            .Replace("）", ")")
            .Replace("局域网直连", extra.GetValueOrDefault("core.frag.lan_direct", "LAN Direct"))
            .Replace("P2P 直连", extra.GetValueOrDefault("core.frag.p2p_direct", "P2P Direct"))
            .Replace("中继保底", extra.GetValueOrDefault("core.frag.relay", "Relay"))
            .Replace("加密中继", extra.GetValueOrDefault("core.frag.encrypted_relay", "Encrypted Relay"));

        string? Fmt(string key, string arg)
            => extra.TryGetValue(key, out var tpl) ? tpl.Replace("{0}", arg) : null;

        if (CoreExactKeyMap.TryGetValue(raw, out var exactKey) && extra.TryGetValue(exactKey, out var exactVal))
            return exactVal;

        if (raw.StartsWith("error: ", StringComparison.Ordinal))
            return Fmt("core.tpl.error", TranslateCoreMessage(raw["error: ".Length..]));
        if (raw.StartsWith("跨网组件启动失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.wan_start_fail", raw["跨网组件启动失败: ".Length..]);
        if (raw.StartsWith("寻址注册拒绝: ", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_reg_rejected", TranslateCoreMessage(raw["寻址注册拒绝: ".Length..]));
        if (raw.StartsWith("中继在线（寻址服务暂不可达，可用连接串直连: ", StringComparison.Ordinal) && raw.EndsWith("）", StringComparison.Ordinal))
            return Fmt("core.tpl.relay_online_coord_down", raw["中继在线（寻址服务暂不可达，可用连接串直连: ".Length..^1]);
        if (raw.StartsWith("寻址服务连接失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_conn_fail", raw["寻址服务连接失败: ".Length..]);
        if (raw.StartsWith("正在解析目标地址 ", StringComparison.Ordinal) && raw.EndsWith("...", StringComparison.Ordinal))
            return Fmt("core.tpl.resolving_addr", raw["正在解析目标地址 ".Length..^3]);
        if (raw.StartsWith("正在解析历史直连地址 ", StringComparison.Ordinal) && raw.EndsWith("...", StringComparison.Ordinal))
            return Fmt("core.tpl.resolving_cached", raw["正在解析历史直连地址 ".Length..^3]);
        if (raw.StartsWith("正在向 ", StringComparison.Ordinal) && raw.EndsWith(" 发起 QUIC 加密握手与身份验证...", StringComparison.Ordinal))
            return Fmt("core.tpl.quic_handshake", raw["正在向 ".Length..^" 发起 QUIC 加密握手与身份验证...".Length]);
        if (raw.StartsWith("发现同局域网设备 ", StringComparison.Ordinal) && raw.EndsWith("，正在建立局域网高速直连...", StringComparison.Ordinal))
            return Fmt("core.tpl.found_lan_device", raw["发现同局域网设备 ".Length..^"，正在建立局域网高速直连...".Length]);
        if (raw.StartsWith("正在连接寻址服务验证设备码 ", StringComparison.Ordinal) && raw.EndsWith("...", StringComparison.Ordinal))
            return Fmt("core.tpl.verifying_code", raw["正在连接寻址服务验证设备码 ".Length..^3]);
        if (raw.StartsWith("正在通过已信任设备密钥获取 ", StringComparison.Ordinal) && raw.EndsWith(" 最新在线地址...", StringComparison.Ordinal))
            return Fmt("core.tpl.trusted_key_lookup", raw["正在通过已信任设备密钥获取 ".Length..^" 最新在线地址...".Length]);
        if (raw.StartsWith("正在查询已信任设备 ", StringComparison.Ordinal) && raw.EndsWith(" 的最新在线地址...", StringComparison.Ordinal))
            return Fmt("core.tpl.trusted_device_lookup", raw["正在查询已信任设备 ".Length..^" 的最新在线地址...".Length]);
        if (raw.StartsWith("检测到同网段内网地址 ", StringComparison.Ordinal) && raw.EndsWith("，正在并发竞速内网直连与跨网穿透...", StringComparison.Ordinal))
            return Fmt("core.tpl.same_subnet_race", raw["检测到同网段内网地址 ".Length..^"，正在并发竞速内网直连与跨网穿透...".Length]);
        if (raw.StartsWith("正在并发发起 IPv6 / UDP 打洞（", StringComparison.Ordinal) && raw.EndsWith(" 个候选地址）与中继保底握手...", StringComparison.Ordinal))
            return Fmt("core.tpl.race_ipv6_udp", raw["正在并发发起 IPv6 / UDP 打洞（".Length..^" 个候选地址）与中继保底握手...".Length]);
        if (raw.StartsWith("正在并发发起 P2P 打洞（", StringComparison.Ordinal) && raw.EndsWith(" 个候选地址）与加密中继握手...", StringComparison.Ordinal))
            return Fmt("core.tpl.race_p2p", raw["正在并发发起 P2P 打洞（".Length..^" 个候选地址）与加密中继握手...".Length]);
        if (raw.StartsWith("正在向 ", StringComparison.Ordinal) && raw.EndsWith(" 个候选直连地址发起 UDP / IPv6 穿透...", StringComparison.Ordinal))
            return Fmt("core.tpl.direct_udp_ipv6", raw["正在向 ".Length..^" 个候选直连地址发起 UDP / IPv6 穿透...".Length]);
        if (raw.StartsWith("网络隧道已打通（", StringComparison.Ordinal) && raw.EndsWith("），正在校验访问密码与设备身份...", StringComparison.Ordinal))
            return Fmt("core.tpl.tunnel_established", TrFrag(raw["网络隧道已打通（".Length..^"），正在校验访问密码与设备身份...".Length]));
        if (raw.StartsWith("connected to host: ", StringComparison.Ordinal))
            return Fmt("core.tpl.connected_to_host", TrFrag(raw["connected to host: ".Length..]));
        if (raw.StartsWith("正在查询设备代码 ", StringComparison.Ordinal) && raw.EndsWith(" 的在线地址与中继路由...", StringComparison.Ordinal))
            return Fmt("core.tpl.lookup_code", raw["正在查询设备代码 ".Length..^" 的在线地址与中继路由...".Length]);
        if (raw.StartsWith("已获取目标节点路由", StringComparison.Ordinal))
            return Fmt("core.tpl.resolved_route", TrFrag(raw["已获取目标节点路由".Length..]));
        if (raw.StartsWith("正在通过 ", StringComparison.Ordinal) && raw.EndsWith(" 尝试穿透连接目标设备...", StringComparison.Ordinal))
            return Fmt("core.tpl.traversal_via", TrFrag(raw["正在通过 ".Length..^" 尝试穿透连接目标设备...".Length]));
        if (raw.StartsWith("正在通过 ", StringComparison.Ordinal) && raw.EndsWith(" 重试连接目标设备...", StringComparison.Ordinal))
            return Fmt("core.tpl.retry_via", TrFrag(raw["正在通过 ".Length..^" 重试连接目标设备...".Length]));
        if (raw.StartsWith("正在尝试局域网直连 ", StringComparison.Ordinal) && raw.EndsWith("...", StringComparison.Ordinal))
            return Fmt("core.tpl.try_lan", raw["正在尝试局域网直连 ".Length..^3]);
        if (raw.StartsWith("已建立跨网安全通道（", StringComparison.Ordinal) && raw.EndsWith("），正在验证设备访问权限...", StringComparison.Ordinal))
            return Fmt("core.tpl.wan_tunnel", TrFrag(raw["已建立跨网安全通道（".Length..^"），正在验证设备访问权限...".Length]));
        if (raw.StartsWith("寻址服务返回异常 (", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_err", TrFrag(raw["寻址服务返回异常 ".Length..]));
        if (raw.StartsWith("寻址服务请求失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_req_fail", raw["寻址服务请求失败: ".Length..]);
        if (raw.StartsWith("寻址服务暂不可达（", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_unreachable", raw["寻址服务暂不可达（".Length..].TrimEnd('）'));
        if (raw.StartsWith("查询寻址服务失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_query_fail", raw["查询寻址服务失败: ".Length..]);
        if (raw.StartsWith("寻址服务返回 HTTP ", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_http_err", raw["寻址服务返回 HTTP ".Length..]);
        if (raw.StartsWith("解析寻址响应失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_parse_fail", raw["解析寻址响应失败: ".Length..]);
        if (raw.StartsWith("批量查询寻址服务失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_batch_query_fail", raw["批量查询寻址服务失败: ".Length..]);
        if (raw.StartsWith("解析批量寻址响应失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_batch_parse_fail", raw["解析批量寻址响应失败: ".Length..]);
        if (raw.StartsWith("访问密码或身份认证失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.auth_fail", raw["访问密码或身份认证失败: ".Length..]);
        if (raw.StartsWith("建立穿透通道失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.tunnel_fail", raw["建立穿透通道失败: ".Length..]);
        if (raw.StartsWith("直连失败 (", StringComparison.Ordinal))
            return Fmt("core.tpl.direct_fail", raw["直连失败 ".Length..]);
        if (raw.StartsWith("无法连接目标地址 ", StringComparison.Ordinal))
            return Fmt("core.tpl.cannot_connect", raw["无法连接目标地址 ".Length..]);
        if (raw.StartsWith("无法解析地址 ", StringComparison.Ordinal))
            return Fmt("core.tpl.cannot_resolve", raw["无法解析地址 ".Length..]);
        if (raw.StartsWith("跨网连接串无效: ", StringComparison.Ordinal))
            return Fmt("core.tpl.invalid_ticket", raw["跨网连接串无效: ".Length..]);
        if (raw.StartsWith("寻址服务注册失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.coord_reg_fail", raw["寻址服务注册失败: ".Length..]);
        if (raw.StartsWith("请求更新接口失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.update_req_fail", raw["请求更新接口失败: ".Length..]);
        if (raw.StartsWith("更新接口返回 HTTP ", StringComparison.Ordinal))
            return Fmt("core.tpl.update_http_err", raw["更新接口返回 HTTP ".Length..]);
        if (raw.StartsWith("解析版本信息失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.update_parse_fail", raw["解析版本信息失败: ".Length..]);
        if (raw.StartsWith("请求更新列表失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.update_list_req_fail", raw["请求更新列表失败: ".Length..]);
        if (raw.StartsWith("解析版本列表失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.update_list_parse_fail", raw["解析版本列表失败: ".Length..]);
        if (raw.StartsWith("HTTP 客户端初始化失败: ", StringComparison.Ordinal))
            return Fmt("core.tpl.http_client_init_fail", raw["HTTP 客户端初始化失败: ".Length..]);

        string replaced = TrFrag(raw);
        return replaced != raw ? replaced : null;
    }

    private const string HostListeningPrefix = "host listening on port ";
    private const string HostListeningCode = " | code: ";
    private const string ClientConnectedPrefix = "client connected: ";
    private const string LanOnlyBlockedPrefix = "仅局域网模式已开启，已拦截公网地址 ";

    /// Sent while the person at the other computer still has to allow the connection.
    public const string AwaitingConsent = "awaiting consent";

    /// The answers of a help program, wrapped into other error texts by the core.
    private static readonly (string Code, string Key)[] ConsentAnswers =
    {
        ("consent-denied", "core.consent_denied"),
        ("consent-timeout", "core.consent_timeout"),
        ("consent-busy", "core.consent_busy")
    };

    private static readonly Dictionary<string, string> SelfRemoteExactKeyMap = new(StringComparer.Ordinal)
    {
        ["仅局域网模式（已关闭外网寻址与中继）"] = "core.lan_only",
        ["已退出仅局域网模式，重启被控服务后恢复跨网连接"] = "core.lan_only_left",
        ["仅局域网模式下未在局域网内发现该设备，请确认双方在同一局域网或直接输入内网/组网 IP"] = "core.lan_only_not_found",
        ["仅局域网模式下未在局域网内发现该设备，请直接输入内网/组网 IP"] = "core.lan_only_not_found",
        ["仅局域网模式已开启，已跳过跨网连接诊断（请在同局域网下重测或直接输入内网/组网 IP）"] = "core.lan_only_no_diag",
        ["仅局域网模式已开启，已跳过在线更新检查"] = "core.lan_only_no_update",
        ["client disconnected"] = "core.client_disconnected",
        [AwaitingConsent] = "core.awaiting_consent"
    };

    /// Core messages that upstream leaves untranslated (they would show up as raw Chinese or English).
    private static string? TranslateSelfRemoteMessage(string raw)
    {
        if (SelfRemoteExactKeyMap.TryGetValue(raw, out var key))
            return T(key);
        foreach (var (code, answer) in ConsentAnswers)
        {
            if (raw.Contains(code, StringComparison.Ordinal))
                return T(answer);
        }
        if (raw.StartsWith("host bind error:", StringComparison.Ordinal))
            return T("core.host_bind");
        if (raw.StartsWith(LanOnlyBlockedPrefix, StringComparison.Ordinal))
            return F("core.lan_only_blocked", raw[LanOnlyBlockedPrefix.Length..]);
        if (raw.StartsWith(ClientConnectedPrefix, StringComparison.Ordinal))
            return F("core.client_connected", raw[ClientConnectedPrefix.Length..]);
        int codeAt = raw.IndexOf(HostListeningCode, StringComparison.Ordinal);
        if (raw.StartsWith(HostListeningPrefix, StringComparison.Ordinal) && codeAt > HostListeningPrefix.Length)
            return F("core.host_listening", raw[HostListeningPrefix.Length..codeAt], raw[(codeAt + HostListeningCode.Length)..]);
        return null;
    }

    public static string TranslateCoreMessage(string raw)
    {
        if (TranslateSelfRemoteMessage(raw ?? "") is { } own)
            return own;
        const string failed = "connect failed: ";
        if (raw != null && raw.StartsWith(failed, StringComparison.Ordinal))
            return TranslateCoreMessage(raw[failed.Length..]);
        var lang = Current;
        if (string.IsNullOrEmpty(raw))
            return raw;

        var extra = GetExtraTable(lang);
        if (extra != null)
        {
            var translated = TranslateCoreExtra(raw, extra);
            if (translated != null)
                return translated;
        }

        if (CoreExactMap.TryGetValue(raw, out var exact))
            return exact;

        if (raw.StartsWith("error: ", StringComparison.Ordinal))
        {
            string inner = TranslateCoreMessage(raw["error: ".Length..]);
            return $"Error: {inner}";
        }
        if (raw.StartsWith("跨网组件启动失败: ", StringComparison.Ordinal))
        {
            string detail = raw["跨网组件启动失败: ".Length..];
            return $"WAN component failed to start: {detail}";
        }
        if (raw.StartsWith("寻址注册拒绝: ", StringComparison.Ordinal))
        {
            string detail = TranslateCoreMessage(raw["寻址注册拒绝: ".Length..]);
            return $"Signaling registration rejected: {detail}";
        }
        if (raw.StartsWith("中继在线（寻址服务暂不可达，可用连接串直连: ", StringComparison.Ordinal) && raw.EndsWith("）", StringComparison.Ordinal))
        {
            string detail = raw["中继在线（寻址服务暂不可达，可用连接串直连: ".Length..^1];
            return $"Relay online (signaling unreachable; direct link available: {detail})";
        }
        if (raw.StartsWith("寻址服务连接失败: ", StringComparison.Ordinal))
        {
            string detail = raw["寻址服务连接失败: ".Length..];
            return $"Failed to connect to signaling server: {detail}";
        }
        if (raw.StartsWith("正在解析目标地址 ", StringComparison.Ordinal) && raw.EndsWith("...", StringComparison.Ordinal))
        {
            string addr = raw["正在解析目标地址 ".Length..^3];
            return $"Resolving target address {addr}...";
        }
        if (raw.StartsWith("正在解析历史直连地址 ", StringComparison.Ordinal) && raw.EndsWith("...", StringComparison.Ordinal))
        {
            string addr = raw["正在解析历史直连地址 ".Length..^3];
            return $"Resolving cached direct address {addr}...";
        }
        if (raw.StartsWith("正在向 ", StringComparison.Ordinal) && raw.EndsWith(" 发起 QUIC 加密握手与身份验证...", StringComparison.Ordinal))
        {
            string addr = raw["正在向 ".Length..^" 发起 QUIC 加密握手与身份验证...".Length];
            return $"Starting QUIC handshake & auth with {addr}...";
        }
        if (raw.StartsWith("正在查询设备代码 ", StringComparison.Ordinal) && raw.EndsWith(" 的在线地址与中继路由...", StringComparison.Ordinal))
        {
            string code = raw["正在查询设备代码 ".Length..^" 的在线地址与中继路由...".Length];
            return $"Looking up online route for device code {code}...";
        }
        if (raw.StartsWith("已获取目标节点路由", StringComparison.Ordinal))
        {
            string rest = raw["已获取目标节点路由".Length..];
            return "Resolved peer route" + TranslateFragments(rest);
        }
        if (raw.StartsWith("正在通过 ", StringComparison.Ordinal) && raw.EndsWith(" 尝试穿透连接目标设备...", StringComparison.Ordinal))
        {
            string mid = raw["正在通过 ".Length..^" 尝试穿透连接目标设备...".Length];
            return $"Attempting traversal via {TranslateFragments(mid)}...";
        }
        if (raw.StartsWith("正在通过 ", StringComparison.Ordinal) && raw.EndsWith(" 重试连接目标设备...", StringComparison.Ordinal))
        {
            string mid = raw["正在通过 ".Length..^" 重试连接目标设备...".Length];
            return $"Retrying connection via {TranslateFragments(mid)}...";
        }
        if (raw.StartsWith("正在尝试局域网直连 ", StringComparison.Ordinal) && raw.EndsWith("...", StringComparison.Ordinal))
        {
            string addr = raw["正在尝试局域网直连 ".Length..^3];
            return $"Trying LAN direct connection to {addr}...";
        }
        if (raw.StartsWith("已建立跨网安全通道（", StringComparison.Ordinal) && raw.EndsWith("），正在验证设备访问权限...", StringComparison.Ordinal))
        {
            string mode = raw["已建立跨网安全通道（".Length..^"），正在验证设备访问权限...".Length];
            return $"Encrypted WAN tunnel established ({TranslateFragments(mode)}), verifying access...";
        }
        if (raw.StartsWith("寻址服务返回异常 (", StringComparison.Ordinal))
        {
            string rest = raw["寻址服务返回异常 ".Length..];
            return "Signaling server error " + TranslateFragments(rest);
        }
        if (raw.StartsWith("寻址服务请求失败: ", StringComparison.Ordinal))
        {
            string rest = raw["寻址服务请求失败: ".Length..];
            return $"Signaling request failed: {rest}";
        }
        if (raw.StartsWith("寻址服务暂不可达（", StringComparison.Ordinal))
        {
            string rest = raw["寻址服务暂不可达（".Length..].TrimEnd('）');
            return $"Signaling server unreachable ({rest})";
        }
        if (raw.StartsWith("访问密码或身份认证失败: ", StringComparison.Ordinal))
        {
            string rest = raw["访问密码或身份认证失败: ".Length..];
            return $"Access password or auth failed: {rest}";
        }
        if (raw.StartsWith("建立穿透通道失败: ", StringComparison.Ordinal))
        {
            string rest = raw["建立穿透通道失败: ".Length..];
            return $"Failed to establish traversal tunnel: {rest}";
        }
        if (raw.StartsWith("直连失败 (", StringComparison.Ordinal))
        {
            string rest = raw["直连失败 ".Length..];
            return $"Direct connection failed {rest}";
        }
        if (raw.StartsWith("无法连接目标地址 ", StringComparison.Ordinal))
        {
            string rest = raw["无法连接目标地址 ".Length..];
            return $"Cannot connect to {rest}";
        }
        if (raw.StartsWith("无法解析地址 ", StringComparison.Ordinal))
        {
            string rest = raw["无法解析地址 ".Length..];
            return $"Cannot resolve address {rest}";
        }
        if (raw.StartsWith("跨网连接串无效: ", StringComparison.Ordinal))
        {
            string rest = raw["跨网连接串无效: ".Length..];
            return $"Invalid direct link: {rest}";
        }
        if (raw.StartsWith("寻址服务注册失败: ", StringComparison.Ordinal))
        {
            string rest = raw["寻址服务注册失败: ".Length..];
            return $"Signaling registration failed: {rest}";
        }
        if (raw.StartsWith("发现同局域网设备 ", StringComparison.Ordinal) && raw.EndsWith("，正在建立局域网高速直连...", StringComparison.Ordinal))
        {
            string inner = raw["发现同局域网设备 ".Length..^"，正在建立局域网高速直连...".Length];
            return $"Found LAN device {inner}, establishing high-speed LAN connection...";
        }
        if (raw.StartsWith("正在连接寻址服务验证设备码 ", StringComparison.Ordinal) && raw.EndsWith("...", StringComparison.Ordinal))
        {
            string code = raw["正在连接寻址服务验证设备码 ".Length..^3];
            return $"Verifying device code {code} with signaling server...";
        }
        if (raw.StartsWith("正在通过已信任设备密钥获取 ", StringComparison.Ordinal) && raw.EndsWith(" 最新在线地址...", StringComparison.Ordinal))
        {
            string code = raw["正在通过已信任设备密钥获取 ".Length..^" 最新在线地址...".Length];
            return $"Fetching latest online address for {code} via trusted key...";
        }
        if (raw.StartsWith("正在查询已信任设备 ", StringComparison.Ordinal) && raw.EndsWith(" 的最新在线地址...", StringComparison.Ordinal))
        {
            string name = raw["正在查询已信任设备 ".Length..^" 的最新在线地址...".Length];
            return $"Querying latest online address for trusted device {name}...";
        }
        if (raw.StartsWith("检测到同网段内网地址 ", StringComparison.Ordinal) && raw.EndsWith("，正在并发竞速内网直连与跨网穿透...", StringComparison.Ordinal))
        {
            string addr = raw["检测到同网段内网地址 ".Length..^"，正在并发竞速内网直连与跨网穿透...".Length];
            return $"Detected same-subnet address {addr}, racing LAN direct & WAN traversal...";
        }
        if (raw.StartsWith("正在并发发起 IPv6 / UDP 打洞（", StringComparison.Ordinal) && raw.EndsWith(" 个候选地址）与中继保底握手...", StringComparison.Ordinal))
        {
            string cnt = raw["正在并发发起 IPv6 / UDP 打洞（".Length..^" 个候选地址）与中继保底握手...".Length];
            return $"Racing IPv6 / UDP hole-punching ({cnt} candidates) with relay fallback...";
        }
        if (raw.StartsWith("正在并发发起 P2P 打洞（", StringComparison.Ordinal) && raw.EndsWith(" 个候选地址）与加密中继握手...", StringComparison.Ordinal))
        {
            string cnt = raw["正在并发发起 P2P 打洞（".Length..^" 个候选地址）与加密中继握手...".Length];
            return $"Racing P2P hole-punching ({cnt} candidates) with encrypted relay...";
        }
        if (raw.StartsWith("正在向 ", StringComparison.Ordinal) && raw.EndsWith(" 个候选直连地址发起 UDP / IPv6 穿透...", StringComparison.Ordinal))
        {
            string cnt = raw["正在向 ".Length..^" 个候选直连地址发起 UDP / IPv6 穿透...".Length];
            return $"Starting UDP / IPv6 traversal across {cnt} direct candidates...";
        }
        if (raw.StartsWith("网络隧道已打通（", StringComparison.Ordinal) && raw.EndsWith("），正在校验访问密码与设备身份...", StringComparison.Ordinal))
        {
            string mode = TranslateFragments(raw["网络隧道已打通（".Length..^"），正在校验访问密码与设备身份...".Length]);
            return $"Tunnel established ({mode}), verifying password & device identity...";
        }
        if (raw.StartsWith("connected to host: ", StringComparison.Ordinal))
        {
            string rest = TranslateFragments(raw["connected to host: ".Length..]);
            return $"Connected to host: {rest}";
        }
        if (raw.StartsWith("查询寻址服务失败: ", StringComparison.Ordinal))
        {
            string detail = raw["查询寻址服务失败: ".Length..];
            return $"Failed to query signaling server: {detail}";
        }
        if (raw.StartsWith("寻址服务返回 HTTP ", StringComparison.Ordinal))
        {
            string code = raw["寻址服务返回 HTTP ".Length..];
            return $"Signaling server returned HTTP {code}";
        }
        if (raw.StartsWith("解析寻址响应失败: ", StringComparison.Ordinal))
        {
            string detail = raw["解析寻址响应失败: ".Length..];
            return $"Failed to parse signaling response: {detail}";
        }
        if (raw.StartsWith("批量查询寻址服务失败: ", StringComparison.Ordinal))
        {
            string detail = raw["批量查询寻址服务失败: ".Length..];
            return $"Failed to batch-query signaling server: {detail}";
        }
        if (raw.StartsWith("解析批量寻址响应失败: ", StringComparison.Ordinal))
        {
            string detail = raw["解析批量寻址响应失败: ".Length..];
            return $"Failed to parse batch signaling response: {detail}";
        }
        if (raw.StartsWith("请求更新接口失败: ", StringComparison.Ordinal))
        {
            string detail = raw["请求更新接口失败: ".Length..];
            return $"Update API request failed: {detail}";
        }
        if (raw.StartsWith("更新接口返回 HTTP ", StringComparison.Ordinal))
        {
            string code = raw["更新接口返回 HTTP ".Length..];
            return $"Update server returned HTTP {code}";
        }
        if (raw.StartsWith("解析版本信息失败: ", StringComparison.Ordinal))
        {
            string detail = raw["解析版本信息失败: ".Length..];
            return $"Failed to parse version info: {detail}";
        }
        if (raw.StartsWith("请求更新列表失败: ", StringComparison.Ordinal))
        {
            string detail = raw["请求更新列表失败: ".Length..];
            return $"Failed to fetch release list: {detail}";
        }
        if (raw.StartsWith("解析版本列表失败: ", StringComparison.Ordinal))
        {
            string detail = raw["解析版本列表失败: ".Length..];
            return $"Failed to parse release list: {detail}";
        }
        if (raw.StartsWith("HTTP 客户端初始化失败: ", StringComparison.Ordinal))
        {
            string detail = raw["HTTP 客户端初始化失败: ".Length..];
            return $"Failed to initialize HTTP client: {detail}";
        }

        return TranslateFragments(raw);
    }

    private static string TranslateFragments(string text)
    {
        return text
            .Replace("设备代码不存在或访问密码错误", "Invalid device code or access password")
            .Replace("尝试次数过多，请稍后再试", "Too many attempts, please try again later")
            .Replace("（无中继地址，候选直连IP=", " (no relay, direct IP candidates=")
            .Replace("（目标中继=", " (relay=")
            .Replace("，候选直连IP=", ", direct IP candidates=")
            .Replace("）", ")")
            .Replace("局域网直连", "LAN Direct")
            .Replace("P2P 直连", "P2P Direct")
            .Replace("中继保底", "Relay")
            .Replace("加密中继", "Encrypted Relay");
    }

    private static readonly Dictionary<string, string> CoreExactMap = new(StringComparer.Ordinal)
    {
        ["未启动"] = "Not started",
        ["已停止"] = "Stopped",
        ["正在连接跨网打洞/中继网络..."] = "Connecting to WAN traversal/relay network...",
        ["跨网就绪（寻址服务 + 中继在线）"] = "WAN Ready (Signaling + Relay Online)",
        ["寻址服务已注册（直连 IPv6/UDP 就绪）"] = "Signaling Registered (Direct IPv6/UDP Ready)",
        ["跨网中继已就绪（未配寻址服，可复制连接串跨网直连）"] = "WAN Relay Ready (No signaling server)",
        ["局域网 / IPv6 直连就绪"] = "LAN / IPv6 Direct Ready",
        ["局域网直连未响应，正在自动切换跨网穿透通道..."] = "LAN direct timed out, switching to WAN traversal...",
        ["正在解析跨网连接串并提取候选路由..."] = "Parsing direct link and extracting routes...",
        ["寻址服务未命中，正在使用本地缓存地址尝试重连..."] = "Signaling missed, retrying with cached address...",
        ["未配置 9 位设备码寻址服务地址：请在「网络与日志」点击「使用公共服务域名」，或直接粘贴被控端复制的 openuu:// 跨网连接串"] = "Signaling server not configured: click \"Use Public Servers\" in Network & Logs, or paste an openuu:// link.",
        ["正在准备对端公钥直连与加密中继路由..."] = "Preparing direct & encrypted relay routes...",
        ["正在初始化本机打洞组件并探测本地 NAT 公网映射..."] = "Initializing NAT traversal and probing public endpoint...",
        ["连接超时：双方中继或直连 UDP 不可达"] = "Connection timed out: relay or direct UDP unreachable",
        ["原连接串可能已变更，正在向寻址服务查询最新地址..."] = "Direct link may be stale, querying signaling server...",
        ["已获取最新在线地址，正在初始化第 2 次穿透重连..."] = "Fetched latest address, starting 2nd traversal attempt...",
        ["检测到本机网络通道可能已失效，正在重建打洞组件并自动重试..."] = "Local network path may be stale, rebuilding traversal engine...",
        ["重试连接超时（22s）：请检查双方网络/代理或自建中继连通性"] = "Retry timed out (22s): check network, proxy, or relay",
        ["正在通过加密中继节点寻呼远端主机..."] = "Reaching remote host via encrypted relay...",
        ["正在穿透双端路由器 NAT 防火墙，协商最优低延迟路径..."] = "Traversing NAT firewalls and negotiating lowest-latency path...",
        ["直连打洞响应较慢，正在并行等待加密中继通道兜底握手（已用时 6s）..."] = "Direct traversal is slow, waiting for encrypted relay fallback (6s)...",
        ["跨网链路延迟较高，仍在持续重试握手中（已用时 11s）..."] = "High WAN latency, continuing handshake retries (11s)...",
        ["仍在等待远端主机响应（16s / 22s 超时保护，请确认被控端在线）..."] = "Still waiting for remote host response (16s / 22s timeout; ensure host is online)...",
        ["直连握手超时，正在切换跨网穿透重试..."] = "Direct handshake timed out, switching to WAN traversal retry...",
        ["跨网握手超时：远端主机未响应身份认证"] = "WAN handshake timed out: remote host did not respond to auth",
        ["连接超时：对方设备离线或中继/UDP 不可达"] = "Connection timed out: remote device offline or relay/UDP unreachable",
        ["握手超时：远端主机未响应身份认证"] = "Handshake timed out: remote host did not respond to auth",
        ["未配置设备码寻址服务器地址 (coord_url)"] = "Signaling server URL (coord_url) is not configured",
        ["未获取到有效的发布版本信息"] = "No valid release info received",
        ["未获取到有效的测试版发布信息"] = "No valid beta release info received",
        ["已最小化"] = "Minimized",
        ["全屏"] = "Fullscreen",
        ["其他桌面"] = "Other Space",
        ["虚拟屏"] = "Virtual Display",
        ["外接屏"] = "External Display"
    };

    private static readonly Dictionary<string, string> Strings = new(StringComparer.Ordinal)
    {
        // Language Selector
        ["lang.card_title"] = "Language",
        ["lang.display_label"] = "Display Language:",
        ["theme.card_title"] = "Appearance",
        ["theme.label"] = "Colors:",
        ["theme.system"] = "Follow Windows",
        ["theme.light"] = "Light",
        ["theme.dark"] = "Dark",
        ["core.host_listening"] = "Ready (port {0}) · Your number: {1}",
        ["core.host_bind"] = "Sharing could not start. SelfRemote may already be running; close it first.",
        ["core.lan_only"] = "LAN only (internet connections are off)",
        ["core.lan_only_left"] = "LAN-only mode is off. Restart sharing to allow internet connections again.",
        ["core.lan_only_blocked"] = "LAN-only mode is on; blocked internet address {0}",
        ["core.lan_only_not_found"] = "Device not found on this network. Use the same network or enter its IP address.",
        ["core.lan_only_no_diag"] = "LAN-only mode is on: internet test skipped.",
        ["core.lan_only_no_update"] = "LAN-only mode is on: update check skipped.",
        ["core.client_connected"] = "Connected: {0}",
        ["home.consent_header"] = "Waiting for permission",
        ["core.awaiting_consent"] = "The other computer is now asking \"Allow remote help?\".",
        ["core.consent_denied"] = "Request declined. Ask for the new number and try again.",
        ["core.consent_timeout"] = "No answer at the other computer. The number is still valid, you can try again.",
        ["core.consent_busy"] = "Another request is already waiting at the other computer. Try again in a moment.",
        ["sess.help_ended"] = "Remote help has ended. You need a new number to connect again.",
        ["core.client_disconnected"] = "Connection ended",
        ["lang.follow_system"] = "Follow System",

        // Groups & Filters
        ["group.frequent"] = "Frequent",
        ["group.work"] = "Work",
        ["group.home"] = "Home",
        ["group.server"] = "Server",
        ["filter.all"] = "All",
        ["filter.starred"] = "Starred",
        ["filter.connected"] = "Connected",

        // Sidebar & Tabs
        ["nav.remote"] = "Connect",
        ["nav.devices"] = "My computers",
        ["nav.security"] = "Security & Access",
        ["nav.network"] = "Network & Logs",
        ["nav.settings"] = "Settings",
        ["nav.history"] = "History",
        ["nav.history_sub"] = "Your past sessions",
        ["nav.general"] = "General",
        ["nav.share"] = "Allow access",
        ["nav.share_sub"] = "Let this computer be controlled remotely",
        ["sidebar.key_active"] = "Your key is active on this PC",
        ["sidebar.key_missing"] = "No key on this PC yet. It cannot control others.",
        ["home.files"] = "Files",
        ["home.terminal"] = "Terminal",
        ["tools.not_connected"] = "Not connected.",
        ["tools.no_answer"] = "The other computer did not answer.",
        ["tools.failed"] = "That did not work.",
        ["term.title"] = "Terminal – {0}",
        ["term.ended"] = "The terminal has ended.",
        ["term.refused"] = "The terminal could not be opened: {0}",
        ["files.title"] = "Files – {0}",
        ["files.up"] = "Up",
        ["files.refresh"] = "Refresh",
        ["files.path"] = "Folder",
        ["files.upload"] = "Send files",
        ["files.download"] = "Download",
        ["files.download_where"] = "Where should it be saved?",
        ["files.new_folder"] = "New folder",
        ["files.rename"] = "Rename",
        ["files.delete"] = "Delete",
        ["files.create"] = "Create",
        ["files.replace"] = "Replace",
        ["files.col_name"] = "Name",
        ["files.col_size"] = "Size",
        ["files.col_changed"] = "Changed",
        ["files.place_home"] = "Home",
        ["files.place_desktop"] = "Desktop",
        ["files.place_downloads"] = "Downloads",
        ["files.place_documents"] = "Documents",
        ["files.loading"] = "Reading…",
        ["files.empty"] = "This folder is empty. Drag files here to send them.",
        ["files.ask_new_folder"] = "Name of the new folder",
        ["files.ask_rename"] = "New name",
        ["files.ask_delete_one"] = "Delete “{0}” for good? It does not go to the recycle bin.",
        ["files.ask_delete_many"] = "Delete {0} items for good? They do not go to the recycle bin.",
        ["files.ask_replace_one"] = "“{0}” is already there. Replace it?",
        ["files.ask_replace_many"] = "{0} items are already there. Replace them?",
        ["files.bad_name"] = "This name is not allowed. Leave out special characters such as / : * ?",
        ["files.skipped_name"] = "“{0}” cannot be saved here because of its name.",
        ["files.progress_many"] = "{0} of {1}: {2}",
        ["files.done_one"] = "“{0}” has been copied.",
        ["files.done_many"] = "{0} files have been copied.",
        ["files.cancelled"] = "Cancelled. {0} of {1} files were copied.",
        ["files.err_not_allowed"] = "The other computer does not allow access to its files.",
        ["files.err_denied"] = "Windows refuses access here.",
        ["files.err_missing"] = "This file or folder does not exist.",
        ["key.card_title"] = "Your key",
        ["key.card_ok"] = "This PC can control others. On a new PC, set it up again with the key file.",
        ["key.card_missing"] = "Choose your master key file. It is only read, never copied.",
        ["key.setup"] = "Set up key",
        ["key.renew"] = "Renew key",
        ["key.pick_title"] = "Choose the master key file",
        ["key.pick_filter"] = "Key file",
        ["key.done"] = "Done. This PC can control others now.",
        ["key.error_file"] = "This is not a key file.",
        ["key.permit_ok"] = "This PC may control others through {0}.",
        ["key.permit_missing"] = "This program belongs to {0} and has to be allowed once. Copy the device id. In the web interface of your server, open “Devices”, then “Unlock admin program”, and paste it. You get a file. Choose it here.",
        ["key.permit_id"] = "Device id",
        ["key.permit_copy"] = "Copy device id",
        ["key.copied"] = "Copied",
        ["key.permit_file"] = "Choose the file",
        ["key.error_permit"] = "This file does not fit. It has to be made for this device id and by the server this program belongs to.",
        ["key.error_other"] = "This key does not belong to this SelfRemote.",
        ["key.error_save"] = "Could not be saved. Restart SelfRemote and try again.",
        ["home.enter_code"] = "Enter number",
        ["home.show_all"] = "Show all",
        ["home.last_helped"] = "Recently helped",
        ["home.no_devices"] = "No saved computers yet.",
        ["home.dev_online"] = "Online, {0}",
        ["home.dev_last"] = "Last connected {0}",
        ["home.dev_offline"] = "Offline",
        ["history.clear"] = "Clear history",
        ["history.empty"] = "No sessions yet.",
        ["history.clear_confirm"] = "Delete the whole history?",
        ["history.today"] = "Today, {0}",
        ["history.yesterday"] = "Yesterday, {0}",
        ["history.running"] = "Running",
        ["history.short"] = "Under 1 min",
        ["history.minutes"] = "{0} min",
        ["history.hours"] = "{0} h {1} min",
        ["nav.devices_sub"] = "Manage all saved hosts and passwords; control multiple computers concurrently",
        ["nav.security_sub"] = "Check host capabilities, Windows service status, and trusted devices",
        ["nav.network_sub"] = "Configure WAN signaling & relay servers and inspect real-time diagnostic logs",
        ["nav.settings_sub"] = "Appearance, language, start and picture",
        ["sec.startup_title"] = "Startup & Auto-Host",
        ["sidebar.host_on"] = "Host: Active",
        ["sidebar.stop"] = "Stop",
        ["sidebar.summary"] = "Active: {0} hosts · {1} win",
        ["sidebar.devices_badge_tip"] = "{0} online / {1} total ({2} connected)",
        ["sidebar.disconnect_all"] = "Disconnect All",

        // Window Chrome & Common Buttons
        ["top.add_device"] = "+ Add Device",
        ["win.minimize"] = "Minimize",
        ["win.max_restore"] = "Maximize / Restore",
        ["win.close_tip"] = "Close window (stays in system tray while active)",
        ["btn.copy"] = "Copy",
        ["btn.cancel"] = "Cancel",
        ["btn.close"] = "Close",
        ["btn.later"] = "Later",
        ["btn.connect"] = "Connect",
        ["btn.disconnect"] = "Disconnect",
        ["btn.cancel_connect"] = "Cancel",
        ["btn.edit"] = "Edit",
        ["btn.open"] = "Open",
        ["btn.clear"] = "Clear",
        ["status.ready"] = "Ready",
        ["status.copy_logs"] = "Copy Logs",

        // Tray Menu
        ["tray.open_main"] = "Open SelfRemote",
        ["tray.toggle_host"] = "Start / Stop Host",
        ["tray.relaunch_admin"] = "Restart as Administrator (Elevated Windows)",
        ["tray.disconnect_all"] = "Disconnect All Sessions",
        ["tray.quit"] = "Quit SelfRemote",
        ["tray.tooltip"] = "SelfRemote - Remote Control",
        ["tray.minimized_log"] = "SelfRemote minimized to system tray",

        // Page 1: Remote Control Home
        ["home.allow_host_title"] = "Allow Control",
        ["home.admin_badge"] = "Admin",
        ["home.elevate_btn"] = "Elevate",
        ["home.elevate_tip"] = "Running as standard user; Windows blocks input to elevated windows. Click to restart as Administrator.",
        ["home.host_start_btn"] = "Start Host",
        ["home.host_running_btn"] = "● Active · Stop",
        ["home.my_code_label"] = "This Device Code",
        ["home.my_pin_label"] = "Persistent Access Password (click eye icon to customize)",
        ["home.custom_pin"] = "Set Custom Password (6–40 chars)…",
        ["home.pin_eye_tip"] = "Show / hide access password",
        ["home.regen_pin_btn"] = "Refresh PIN ▾",
        ["home.regen_6"] = "Generate 6-Digit PIN",
        ["home.regen_8"] = "Generate 8-Char Strong Password",
        ["home.copy_invite"] = "Copy Invite",
        ["home.copy_code_pin"] = "Copy number",
        ["home.host_idle_hint"] = "Allows LAN & WAN connections once enabled (locks after 5 wrong attempts)",
        ["home.partner_target_tip"] = "e.g. 601 550 599 or 192.168.1.10",
        ["home.partner_pin_label"] = "Access Password (optional if trusted)",
        ["home.partner_pin_ph"] = "Leave blank if trusted",
        ["home.partner_pin_eye_tip"] = "Show / hide password",
        ["home.direct_port_label"] = "Direct Port",
        ["home.connect_pick_apps"] = "Open single programs only",
        ["home.connecting_dots"] = "Connecting...",
        ["home.connect_desktop"] = "Remote Desktop",
        ["home.connect_desktop_tip"] = "Open the remote full desktop immediately after connecting",
        ["home.connecting_header_sec"] = "Connecting · {0}   ({1}s)",
        ["home.connecting_header"] = "Connecting · {0}",
        ["home.lan_strip_title"] = "Found in your home network",
        ["home.active_sessions_heading"] = "Active Remote Sessions ({0})",
        ["home.manage_all_windows"] = "Manage All in Devices",
        ["home.manage_all"] = "Manage All",
        ["home.open_win_count"] = "{0} window(s) open",
        ["home.audio_muted"] = "Muted",
        ["home.audio_on"] = "Remote Audio",
        ["home.audio_tip"] = "Toggle receiving audio from the remote computer",
        ["home.mute_host_chk"] = "Mute Host",
        ["home.mute_host_tip"] = "Automatically mute the remote computer's speakers while streaming audio",
        ["home.refresh_apps"] = "Refresh Apps",
        ["home.full_desktop"] = "Full Desktop",
        ["home.connecting_step_sec"] = "{0}  ({1}s)",
        ["home.syncing_apps"] = "Encrypted connection established. Loading shareable apps...",

        // Page 2: Device List
        ["dev.search_ph"] = "Search alias / code / IP...",
        ["dev.search_tip"] = "Search by alias, device code, or IP...",
        ["dev.refresh_online"] = "↻ Refresh Online Status",
        ["dev.empty_title"] = "No Saved Devices Yet",
        ["dev.empty_nomatch"] = "No Matching Devices",
        ["dev.empty_desc"] = "Add your home, office, or server computers here with saved names and passwords for 1-click concurrent control.",
        ["dev.add_first"] = "+ Add First Device",
        ["dev.drawer_title"] = "Active Workspace:",
        ["dev.drawer_refresh"] = "Refresh Apps",
        ["dev.unstar_tip"] = "Unpin favorite",
        ["dev.star_tip"] = "Pin as favorite",
        ["dev.remove_tip"] = "Remove device",
        ["dev.status_controlling"] = "● Controlling · {0}",
        ["dev.status_connected"] = "Connected",
        ["dev.status_connecting"] = "Connecting...",
        ["dev.saved_pw_tag"] = " · Saved PIN",
        ["dev.pick_apps_count"] = "Apps ({0})",
        ["dev.remote_desktop"] = "Desktop",
        ["dev.single_programs"] = "Programs",
        ["dev.one_click_conn"] = "Connect",
        ["dev.drawer_conn_sec"] = "Connecting to {0}: {1} ({2}s)",
        ["dev.drawer_conn"] = "Connecting to {0}: {1}",
        ["dev.drawer_syncing"] = "Loading shareable apps on {0}...",
        ["dev.app_win_count"] = "{0} win",

        // Device Book Store
        ["online.lan"] = "LAN Online",
        ["online.wan"] = "Remote Online",
        ["online.offline"] = "Offline",
        ["route.direct"] = "Iroh direct",
        ["route.relay"] = "SelfRemote relay",
        ["tier.lan"] = "LAN Direct",
        ["tier.p2p"] = "P2P Direct",
        ["tier.relay"] = "Relay",
        ["book.ticket_with_code"] = "{0} (Direct Link)",
        ["book.ticket_only"] = "Direct Link",
        ["book.default_pc"] = "Remote PC",
        ["book.default_device"] = "Remote Device ({0})",

        // Page 3: Security & Quality
        ["sec.capture_title"] = "Smoothness & Window Capture",
        ["sec.default_quality_label"] = "Default Quality:",
        ["quality.auto"] = "Auto",
        ["quality.high"] = "Original",
        ["quality.locked"] = "Locked Original",
        ["quality.balanced"] = "Balanced",
        ["quality.smooth"] = "Smooth",
        ["quality.low"] = "Fast",
        ["quality.lan_unlimited"] = "Unlimited",
        ["quality.auto.detail"] = "Adaptive quality based on network latency",
        ["quality.high.detail"] = "Crisp HD (up to 2560P · 60 FPS)",
        ["quality.locked.detail"] = "Fixed resolution up to 2560 px on the long edge. FPS drops on slow links.",
        ["quality.balanced.detail"] = "Balanced clarity (1080P · 45 FPS)",
        ["quality.smooth.detail"] = "Data saver (720P · 30 FPS)",
        ["quality.low.detail"] = "Ultra-low bitrate (540P · 24 FPS)",
        ["quality.lan_unlimited.detail"] = "Direct/P2P only: native 1:1 resolution, uncapped display refresh rate & bitrate, ignores dynamic resolution",
        ["sec.max_fps_label"] = "Max Frame Rate:",
        ["sec.fps30"] = "30 FPS (Saver)",
        ["sec.fps45"] = "45 FPS (Balanced)",
        ["sec.fps60"] = "60 FPS (Ultra)",
        ["sec.dyn_res"] = "Dynamic resolution boost (adapts while scrolling/relayed; restores crisp text at rest)",
        ["sec.lan_unlimited_quality"] = "Show Unlimited option in Quality menu (Direct/P2P only, high bandwidth & power)",
        ["sec.lan_unlimited_quality_hint"] = "Direct LAN/P2P connections only (not relay): ignores dynamic resolution and streams native 1:1 pixels at full display refresh rate and high bitrate.",
        ["sec.debug_hud"] = "Show video debug HUD (codec, bitrate, FPS, and decode latency overlay)",
        ["sec.synergy_title"] = "Input, Remote Audio & Clipboard Synergy",
        ["sec.remote_audio"] = "Stream remote audio (forward app or full desktop audio to controller)",
        ["sec.mute_host_audio"] = "Auto-mute host speakers while streaming audio (restored on disconnect)",
        ["sec.clipboard_sync"] = "Bidirectional clipboard sync (auto-sync text, images & files across hosts)",
        ["sec.notif_sync"] = "Sync remote notification banners and taskbar unread badge counts",
        ["sec.map_ctrl_cmd"] = "Map Ctrl shortcuts to Mac Command (⌘) when controlling macOS",
        ["sec.invert_remote_scroll"] = "Invert remote scroll direction (useful when natural scrolling or reversed mouse wheel is enabled)",
        ["sec.silent_click"] = "Silent click mode (restore host cursor after click)",
        ["sec.hover_cursor"] = "Sync remote cursor shape",
        ["sec.prevent_sleep"] = "Prevent sleep while hosting",
        ["sec.env_title"] = "Windows Host Environment Status",
        ["sec.env_dwm"] = "✅  DWM per-window capture + DXGI Desktop Duplication: Ready",
        ["sec.env_mf"] = "✅  Media Foundation low-latency H.264 / HEVC pipeline: Ready",
        ["sec.env_uipi_std"] = "ℹ  Elevated window input (UIPI): Running as standard user (restart as Admin to control elevated apps)",
        ["sec.env_uipi_admin"] = "✅  Elevated window input (UIPI): Running as Administrator (full control over all windows)",
        ["sec.relaunch_admin_btn"] = "Restart as Admin",
        ["sec.trusted_heading"] = "Inbound Trusted Controllers ({0})",
        ["sec.revoke_trust"] = "Revoke Trust",
        ["sec.revoke_all_trust"] = "Revoke All",
        ["sec.require_pin_always"] = "Always require access password (disable passwordless reconnect)",
        ["sec.trusted_empty"] = "No remote controllers are currently authorized for passwordless access.",
        ["home.remember_device"] = "Remember this device (save & allow passwordless reconnect)",
        ["client.pw_prompt_title"] = "Enter Access Password",
        ["client.pw_prompt_desc"] = "No password is saved for \"{0}\". Enter the access password for this connection:",
        ["client.pw_prompt_save"] = "Save password & allow passwordless reconnect",
        ["client.pw_prompt_connect"] = "Connect",
        ["client.pw_prompt_cancel"] = "Cancel",
        ["state.trust_revoked_all"] = "Revoked passwordless inbound trust for all devices",

        // Page 4: Network & Logs
        ["net.wan_title"] = "WAN Routing & Server Configuration (LAN mDNS ➔ IPv6 ➔ STUN P2P ➔ Relay ➔ Global Fallback)",
        ["net.coord_label"] = "Signaling (Coord):",
        ["net.relay_label"] = "Traversal (Relay):",
        ["net.token_label"] = "Relay Auth Token:",
        ["net.token_ph"] = "Optional auth token",
        ["net.public_fallback"] = "Allow global public relay fallback",
        ["net.allow_insecure"] = "Allow self-signed TLS",
        ["net.direct_interface"] = "Allow direct P2P over physical adapters",
        ["net.direct_interface_hint"] = "Uses system routing by default and if probing fails. Enabling this may bypass your proxy or VPN and reveal your public IP to STUN servers and peers. After saving, restart SelfRemote and its background service if enabled.",
        ["net.cross_subnet_lan"] = "Allow cross-subnet private IP direct probing (multi-VLAN / Site-to-Site VPN)",
        ["net.cross_subnet_lan_hint"] = "Probes only the same /24 subnet by default. Enable to race certificate-pinned QUIC probes to other RFC1918 private IPs during device-code connections (for enterprise multi-VLANs, large subnets, or router-level ZeroTier / EasyTier / WireGuard Site-to-Site VPNs).",
        ["net.lan_only"] = "LAN / Intranet-Only Mode (isolate all WAN requests)",
        ["net.lan_only_hint"] = "Completely disables WAN coordination, relays, and STUN. Allows only LAN mDNS discovery and direct private/intranet/mesh-VPN IP connections.",
        ["net.use_public"] = "Use Public Servers",
        ["net.save_btn"] = "Save Network Config",
        ["net.logs_title"] = "Real-Time Diagnostic Logs",
        ["net.save_log"] = "Save log",
        ["net.save_log_hint"] = "A file to send, without screen contents, passwords and names",
        ["net.save_log_failed"] = "The log could not be saved.",
        ["net.copy_report"] = "Copy Report",
        ["net.open_log_dir"] = "Open Log Folder",
        // Log Levels
        ["log.debug"] = "All (DEBUG+)",
        ["log.info"] = "Info (INFO+)",
        ["log.warn"] = "Warn (WARN+)",
        ["log.error"] = "Errors Only",

        // Updates

        // Anti-Fraud Warning Dialog

        // Device Editor Dialog
        ["editor.win_title"] = "Manage Remote Device",
        ["editor.add_heading"] = "Add Remote Device",
        ["editor.edit_heading"] = "Edit Remote Device",
        ["editor.subtitle"] = "Save the code or link and password for instant 1-click concurrent control",
        ["editor.alias_label"] = "Device Alias",
        ["editor.alias_ph"] = "e.g. Home PC / Office Mac Studio",
        ["editor.target_label"] = "Number or IP address",
        ["editor.target_ph"] = "9-digit code or IP",
        ["editor.port_label"] = "Port",
        ["editor.pw_label"] = "Access Password (for 1-click connect)",
        ["editor.pw_ph"] = "Optional",
        ["editor.group_label"] = "Group",
        ["editor.notes_label"] = "Notes (optional)",
        ["editor.notes_ph"] = "Optional notes",
        ["editor.favorite_chk"] = "Pin to top of frequent devices",
        ["editor.save_btn"] = "Save Device",

        // ProxyWindow & DragOut Transfer
        ["proxy.syncing"] = "Syncing remote app display...",
        ["proxy.hevc_missing_title"] = "HEVC decoder unavailable — falling back to H.264...",
        ["proxy.hevc_missing_hint"] = "Requested H.264 from the remote host. If video still does not appear, update SelfRemote on the remote host or install HEVC Video Extensions from Microsoft Store.",
        ["proxy.close_remote"] = "✕ Close App",
        ["proxy.close_remote_tip"] = "Close this window on the remote computer (⌘W / Alt+F4)",
        ["proxy.default_title"] = "Remote Window",
        ["proxy.audio_on_tip"] = "Remote audio on (click to mute)",
        ["proxy.quality_btn_tip"] = "Quality: {0} ({1}) · Click to switch",
        ["proxy.audio_muted_tip"] = "Remote audio muted (click to unmute)",
        ["proxy.close_stream"] = "✕ Hide",
        ["proxy.exit_desktop"] = "✕ Exit Remote",
        ["proxy.close_stream_tip"] = "Close local mirror window only (keeps remote app running)",
        ["proxy.dock_bar_above_tip"] = "Move floating toolbar outside above the window (unblocks remote menu/tab bar)",
        ["proxy.dock_bar_inside_tip"] = "Dock toolbar back inside the window (auto-hide on hover)",
        ["proxy.win_keys_btn"] = "Keys",
        ["proxy.win_keys_tip"] = "Send keys that your own computer would keep for itself",
        ["proxy.phone_back"] = "Back  (right click)",
        ["proxy.phone_home"] = "Home screen  (middle click)",
        ["proxy.phone_recents"] = "Recent apps",
        ["proxy.phone_notifications"] = "Notifications",
        ["proxy.win_key_cad"] = "Security / Login",
        ["proxy.win_key_taskmgr"] = "Task Manager",
        ["proxy.win_key_alttab"] = "Switch Window",
        ["proxy.win_key_altf4"] = "Close Window",
        ["proxy.win_key_wind"] = "Show Desktop",
        ["proxy.win_key_winr"] = "Run",
        ["proxy.win_key_copy"] = "Copy",
        ["proxy.win_key_paste"] = "Paste",
        ["proxy.waiting_stream"] = "Waiting for video stream...",
        ["proxy.drop_default"] = "Drop files to send to remote window",
        ["proxy.drop_multi"] = "Drop {0} files to send to {1}",
        ["proxy.drop_single"] = "Drop file to send to {0}",
        ["proxy.drop_target_fallback"] = "remote window",
        ["proxy.unread_desc"] = "{0} ({1} unread)",
        ["proxy.hud_idle_fps"] = "0 FPS (Idle)",
        ["proxy.hud_live_fps"] = "Rx {0}/Tx {1} FPS",
        ["proxy.hud_idle_gap"] = "Gap -",
        ["proxy.hud_live_gap"] = "Max gap {0}ms",
        ["proxy.hud_scale_dyn"] = "Adaptive",
        ["proxy.hud_scale_hd"] = "Retina HD",
        ["proxy.hud_line2"] = "{0}: {1}×{2} ({3:F2}x {4}) | Dec {5:F2}ms",
        ["proxy.hud_line3"] = "Logical: {0}×{1} pt | Frame: {2}KB({3})",
        ["proxy.hud_line4"] = "Link: {0}",
        ["proxy.log_click"] = "Click ({0:F0}, {1:F0}) win={2}",
        ["proxy.log_skip_file"] = "Skipped oversized or invalid file: {0}",
        ["proxy.log_sending_files"] = "Sending {0} file(s) to remote window...",
        ["proxy.log_dragout"] = "Dragging {0} remote file(s) — drop onto Desktop or Explorer",
        ["drag.receiving_placeholder"] = "Receiving",
        ["drag.sending_out"] = "Transferring",
        ["drag.completed"] = "✓ Completed ({0})",
        ["drag.failed"] = "✕ Transfer interrupted; temporary file cleaned up",
        ["drag.cancelled"] = "Transfer cancelled",
        ["drag.cancel_tip"] = "Cancel transfer",

        // AppState, Sessions, Host & Shared Logs
        ["app.log_admin_restored"] = "[Host] Automatically restored host listener as Administrator",
        ["host.coord_off"] = "Host listener off",
        ["host.log_prefix"] = "[Host] {0}",
        ["input.log_prefix"] = "[Input] {0}",
        ["clip.log_prefix"] = "[Clipboard] {0}",
        ["clip.log_sync_files"] = "[Clipboard] Syncing {0} file(s) to connected peers...",
        ["clip.applied_files"] = "Synced remote files to clipboard (Ctrl+V to paste): {0}",
        ["clip.applied_text"] = "Synced remote clipboard text ({0} chars)",
        ["clip.applied_img"] = "Synced remote clipboard image ({0} KB)",
        ["state.err_empty_target"] = "Enter a number or an IP address",
        ["state.disconnected_all"] = "Disconnected all remote sessions",
        ["state.deleted_device"] = "Removed device: {0}",
        ["state.wan_save_failed"] = "[Network] Could not save settings. Please try again.",
        ["state.wan_service_unconfirmed"] = "[Network] Saved locally. Check the background service version and status, then save again to confirm sync.",
        ["state.direct_interface_saved"] = "[Network] Saved P2P settings. Restart SelfRemote and its background service if enabled.",
        ["state.wan_saved_restart"] = "[Network] WAN config saved (restart Host to re-register device code)",
        ["state.wan_saved"] = "[Network] WAN signaling & relay config saved",
        ["state.host_start_fail"] = "Failed to start Host service (check if port is in use)",
        ["state.host_stopped"] = "[Host] Host listener stopped",
        ["state.host_streams_stopped"] = "[Host] Stopped all active screen streams",
        ["state.trust_revoked"] = "Revoked trust for: {0}",
        ["state.host_applist_fail"] = "[Host] Failed to list apps: {0}",
        ["state.host_pasted_drops"] = "[Host] Received and pasted {0} dropped file(s)",
        ["state.copied_code"] = "Copied device code: {0}",
        ["state.invite_text"] = "[SelfRemote]\nNumber: {0}",
        ["state.copied_invite"] = "Copied device code and access password",
        ["state.copied_logs"] = "[Logs] Copied diagnostic logs to clipboard",
        ["state.cleared_logs"] = "[Logs] Diagnostic logs cleared",
        ["state.admin_cancelled"] = "Administrator elevation cancelled",

        // RemotePeerSession & Host Capture / Input / Notifications
        ["sess.disconnected"] = "Not Connected",
        ["sess.connecting_to"] = "Connecting to {0}...",
        ["sess.handshaking"] = "Handshaking...",
        ["sess.reauth_pin_needed"] = "This host requires re-entering its access PIN to restore passwordless trust. Enter the PIN above and reconnect.",
        ["sess.log_disconnected"] = "[{0}] Disconnected",
        ["sess.log_opening_app"] = "[{0}] Opening remote app: {1}...",
        ["sess.full_desktop_alias"] = "Full Desktop ({0})",
        ["host.input_pasted"] = "Pasted dropped files: {0}",
        ["host.input_no_win"] = "Remote input dropped: target window not found (win={0})",
        ["host.input_text"] = "Committed text: {0}",
        ["host.uipi_admin_win"] = "Elevated Window",
        ["host.uipi_warn"] = "UIPI blocked: \"{0}\" is running as Administrator. Click \"Elevate\" on the host.",
        ["host.cap_start_desktop"] = "Streaming full desktop ({0}×{1})",
        ["host.cap_stop_desktop"] = "Stopped full desktop stream",
        ["host.cap_start_win"] = "Streaming window: {0} - {1}",
        ["host.cap_desktop_title"] = "Remote Desktop - {0}",
        ["host.cat_menu"] = "Menu",
        ["host.cat_full_desktop"] = "Full Desktop ({0})",
        ["host.cat_wechat"] = "WeChat",
        ["host.notif_unread"] = "New message (unread: {0})",
        ["client.notif_default"] = "New message",
        ["video.hevc_missing"] = "HEVC Video Extensions missing; install from Microsoft Store or switch to H.264",

        // Windows Background Service Mode (SYSTEM / Lock Screen / UAC / Auto-Start)
        ["home.service_badge"] = "Service",
        ["home.service_badge_tip"] = "SelfRemote is running as a SYSTEM background service: supports unattended boot, lock-screen unlock, and UAC prompts.",
        ["sec.env_svc_running"] = "✅  Background System Service (SYSTEM): Running (supports boot auto-start, lock-screen unlock & UAC)",
        ["sec.env_svc_connecting"] = "Background System Service (SYSTEM): Connecting to session host worker...",
        ["sec.env_svc_stopped"] = "⚠  Background System Service (SYSTEM): Installed but stopped (start to enable lock-screen unlock & boot auto-start)",
        ["sec.env_svc_not_installed"] = "ℹ  Background System Service (SYSTEM): Not installed (lock-screen password UI & UAC are blocked by Windows; install recommended)",
        ["sec.svc_install_btn"] = "Install Service",
        ["sec.svc_start_btn"] = "Start Service",
        ["sec.svc_restart_btn"] = "Restart Service",
        ["sec.svc_uninstall_btn"] = "Uninstall Service",
        ["sec.service_autostart"] = "Auto-start Host at boot (connect & unlock remotely before Windows login)",
        ["sec.launch_at_startup"] = "Launch SelfRemote automatically at startup (pre-login ready in Service Mode)",
        ["sec.auto_start_host"] = "Automatically start Host Mode on launch (ready for remote connections)",
        ["sec.show_tray_icon"] = "Show SelfRemote icon in system tray",
        ["sec.minimize_to_tray"] = "Minimize to system tray when closing the main window",
        ["sec.tray_hint"] = "When off, closing the window exits SelfRemote while idle; active host or remote sessions still minimize automatically to prevent accidental disconnects.",
        ["app.log_host_auto_started"] = "[Host] Automatically started Host Mode on launch",
        ["svc.log_autostart_on"] = "[Startup] Launch at startup enabled",
        ["svc.log_autostart_off"] = "[Startup] Launch at startup disabled",
        ["svc.log_autostart_fail"] = "[Startup] Failed to update launch at startup: {0}",
        ["host.secure_desktop_blocked"] = "Windows Secure Desktop (Lock Screen/UAC) blocked access; install SelfRemote Background Service in Settings.",
        ["host.input_locked_single_win"] = "Windows is locked on Secure Desktop; switch to Full Desktop to unlock before interacting with single windows.",
        ["svc.log_installing"] = "[Service] Migrating config and installing SelfRemote Windows Service...",
        ["svc.log_installed"] = "[Service] SelfRemote Windows Service installed and running (lock screen, UAC & boot auto-start enabled)",
        ["svc.portable_no_service"] = "Permanent access needs the installed version. Please run SelfRemote-Admin-Setup.exe.",
        ["svc.log_install_fail"] = "[Service] Failed to install service: {0}",
        ["svc.log_starting"] = "[Service] Starting SelfRemote Windows Service...",
        ["svc.log_started"] = "[Service] SelfRemote Windows Service started",
        ["svc.log_start_fail"] = "[Service] Failed to start service: {0}",
        ["svc.log_restarting"] = "[Service] Restarting SelfRemote Windows Service...",
        ["svc.log_restarted"] = "[Service] SelfRemote Windows Service restarted",
        ["svc.log_uninstalling"] = "[Service] Stopping and uninstalling SelfRemote Windows Service...",
        ["svc.log_uninstalled"] = "[Service] SelfRemote Windows Service uninstalled (switched back to standalone mode)",
        ["svc.log_uninstall_fail"] = "[Service] Failed to uninstall service: {0}",

        // Link Health Diagnostics ("链路检测")
        ["nav.diagnostics"] = "Link Check",
        ["nav.diagnostics_sub"] = "Select a saved device to diagnose lag, latency spikes, blurry text, and routing bottlenecks",
        ["devices.menu_diagnose"] = "Link Check",
        ["diag.level_good"] = "Excellent",
        ["diag.level_warn"] = "Suboptimal",
        ["diag.level_crit"] = "Issue Found",
        ["diag.empty_devices_title"] = "No Saved Devices Yet",
        ["diag.empty_devices_desc"] = "Add a remote device with its access password (or connect once first), then select it on the left to start link diagnostics.",
        ["diag.select_device_header"] = "Select Device to Check",
        ["diag.need_pw_badge"] = "Password required before testing",
        ["diag.live_session_tag"] = "Connected · Live Check",
        ["diag.last_checked"] = "Last checked {0} · Showing cached result, click Run Again to refresh",
        ["diag.mode_live_desc"] = "Currently connected — runs non-disruptively alongside your live stream and analyzes real-time clarity & frame pacing",
        ["diag.mode_probe_desc"] = "Runs a ~4-second encrypted speed & jitter check and disconnects cleanly without interrupting active sessions",
        ["diag.start_btn"] = "Start Check",
        ["diag.retest_btn"] = "Run Again",
        ["diag.pw_required_title"] = "Access Password Required",
        ["diag.pw_required_desc"] = "Link diagnostics must authenticate with the remote host to measure real throughput and stream health. Enter its access password:",
        ["diag.pw_placeholder"] = "Enter device access password",
        ["diag.pw_remember"] = "Save password to device list",
        ["diag.ready_title"] = "Ready to Diagnose Link",
        ["diag.ready_desc"] = "Checks direct vs. relay routing, latency spikes & Wi-Fi jitter, video bandwidth, blurry resolution scaling, and hardware health.",
        ["diag.running_hint"] = "Exchanging encrypted probe packets with the remote device (~3–5 seconds)…",
        ["diag.stage_handshake"] = "Authenticating and opening encrypted diagnostic channel…",
        ["diag.stage_path"] = "Checking P2P direct path upgrade & local proxy environment…",
        ["diag.stage_latency"] = "Sampling round-trip latency and jitter spikes…",
        ["diag.stage_bandwidth"] = "Measuring host-to-client video bandwidth and packet loss…",
        ["diag.stage_summary"] = "Summarizing dual-end codec and system health…",
        ["diag.copy_report_btn"] = "Copy Report",
        ["diag.copied_btn"] = "Copied",
        ["diag.pill_channel"] = "Route",
        ["diag.pill_rtt"] = "Avg Latency",
        ["diag.pill_jitter"] = "Jitter",
        ["diag.pill_bw"] = "Bandwidth",
        ["diag.pill_loss"] = "Packet Loss",
        ["diag.tune_title"] = "One-Click Clarity & Smoothness Tuning",
        ["diag.btn_lock_high"] = "Lock High Clarity (Sharp Text)",
        ["diag.btn_smooth_anti_lag"] = "Smooth Anti-Lag Mode (Responsive)",
        ["diag.btn_auto_balanced"] = "Auto Balanced",
        ["diag.preset_high_name"] = "High Clarity",
        ["diag.preset_smooth_name"] = "Smooth Anti-Lag",
        ["diag.preset_balanced_name"] = "Balanced",
        ["diag.preset_auto_name"] = "Auto Balanced",
        ["diag.opt_applied_live"] = "Switched live stream to \"{0}\" — active immediately",
        ["diag.opt_saved_next"] = "Saved \"{0}\" preset for this device — applies on connect",
        ["diag.fail_hero_title"] = "Could Not Reach Device for Diagnostics",
        ["diag.fail_hint_general"] = "Make sure Host Mode is enabled on the remote computer, it is online, and the access password is correct.",
        ["diag.fail_hint_tun"] = "Detected local tunnel {0}. Review physical adapter settings in Network & Logs.",
        ["diag.cat_path"] = "Connection Route",
        ["diag.cat_lag"] = "Lag & Bandwidth",
        ["diag.cat_clarity"] = "Image Clarity",
        ["diag.cat_device"] = "Device & Hardware",
        ["diag.path_lan_title"] = "High-Speed LAN Direct (Optimal)",
        ["diag.path_lan_desc"] = "Traffic stays directly inside your local router with near-zero latency and no external bandwidth cap.",
        ["diag.path_p2p_v6_title"] = "Direct IPv6 Peer-to-Peer",
        ["diag.path_p2p_v4_title"] = "Direct IPv4 Hole-Punched P2P",
        ["diag.path_p2p_desc"] = "Both computers are connected directly peer-to-peer without relay throttling; speed is only bounded by ISP upload bandwidth.",
        ["diag.path_tun_note"] = "(Note: local VPN/TUN {0} is active; bypass SelfRemote if drops occur.)",
        ["diag.path_missed_lan_title"] = "Same LAN Subnet Detected, Yet Routed via WAN Relay!",
        ["diag.path_missed_lan_desc"] = "Both devices appear to share a local subnet, but direct LAN UDP failed and fell back to WAN relay. Check VPN/TUN proxies, Guest Wi-Fi AP isolation, or firewall rules on UDP port 39481.",
        ["diag.path_relay_tun_title"] = "Routed via Relay (Local VPN / TUN Proxy Active)",
        ["diag.path_relay_tun_desc"] = "Local tunnel {0} may affect UDP hole punching. Check the physical adapter option in Network & Logs.",
        ["diag.path_relay_title"] = "Routed via Encrypted Relay",
        ["diag.path_relay_desc"] = "Strict NAT/firewalls on both networks prevented direct UDP hole-punching, so media is forwarded via relay with lower peak bandwidth.",
        ["diag.path_relay_peer_no_v6"] = "Your machine has IPv6 — enabling IPv6 on the remote router as well will usually unlock fast direct P2P!",
        ["diag.path_relay_local_no_v6"] = "Enabling IPv6 on both routers (or deploying a self-hosted relay) can significantly boost throughput.",
        ["diag.lag_jitter_title"] = "Latency Spikes or Packet Loss (Avg {0} ms, Peak {1} ms)",
        ["diag.lag_jitter_desc"] = "Jitter is {0} ms with {1}% loss — the classic cause of periodic cursor freezes. Usually caused by weak Wi-Fi signal, cellular hotspot spikes, or background downloads. Use 5GHz Wi-Fi / Ethernet or enable Smooth Anti-Lag Mode.",
        ["diag.lag_high_rtt_title"] = "High Round-Trip Latency ({0} ms)",
        ["diag.lag_high_rtt_desc"] = "Long physical distance, cross-ISP routing, or distant relay hop adds noticeable input delay. Smooth Anti-Lag Mode helps minimize queueing delay.",
        ["diag.lag_low_bw_title"] = "Limited Video Bandwidth ({0} Mbps)",
        ["diag.lag_low_bw_desc"] = "Static text works fine, but fast window dragging or video playback can saturate this link and drop frames. Smooth Anti-Lag Mode is recommended.",
        ["diag.bw_sufficient"] = "Ample Bandwidth",
        ["diag.lag_good_title"] = "Low Latency & Stable ({0} ms · {1})",
        ["diag.lag_good_desc"] = "Jitter is only {0} ms with negligible packet loss — mouse and keyboard input will feel crisp and responsive.",
        ["diag.clarity_scaled_title"] = "Auto Resolution Scaling Active (~{0}% Native Clarity)",
        ["diag.clarity_scaled_desc"] = "Mystery solved: to keep input responsive over constrained bandwidth/latency, the encoder scaled down to {0} ({1}). Click \"Lock High Clarity\" above if you prefer razor-sharp text!",
        ["diag.clarity_h264_relay_title"] = "Using Legacy H.264 Codec Over Relay",
        ["diag.clarity_h264_relay_desc"] = "H.264 needs ~40% more bandwidth than HEVC (H.265) for the same sharpness; clicking a tuning preset above enables HEVC preference.",
        ["diag.clarity_win_no_hevc_desc"] = "Local Windows lacks the HEVC (H.265) hardware decoder extension, forcing H.264; installing HEVC Video Extensions improves clarity on slow links.",
        ["diag.clarity_live_good_title"] = "Streaming at Crisp High Resolution ({0} · {1})",
        ["diag.clarity_live_good_desc"] = "No aggressive downscaling is active — text and UI edges are rendering at high clarity.",
        ["diag.clarity_pred_uhd_title"] = "Ready for Full 2K/Retina 60 FPS Native Clarity",
        ["diag.clarity_pred_uhd_desc"] = "Measured bandwidth easily supports native high-DPI streaming with sharp text and smooth motion.",
        ["diag.clarity_pred_relay_ok_title"] = "Moderate Relay Speed — Adaptive Scaling May Engage",
        ["diag.clarity_pred_relay_ok_desc"] = "Over relay, SelfRemote moderately caps resolution by default to prevent lag. Pre-select \"Lock High Clarity\" above for sharper text/code.",
        ["diag.clarity_pred_hd_title"] = "Supports Stable 1080p–2K HD Streaming",
        ["diag.clarity_pred_hd_desc"] = "Bandwidth is well suited for crisp everyday office work, coding, and browsing.",
        ["diag.clarity_pred_low_title"] = "Tight Bandwidth ({0} Mbps) — Auto Downscaling Expected",
        ["diag.clarity_pred_low_desc"] = "Due to low throughput, resolution will scale down automatically and text may look softer; choose High Clarity or Smooth mode above based on your task.",
        ["diag.dev_perm_missing_title"] = "Remote Host Is Missing Screen or Input Permissions!",
        ["diag.dev_perm_missing_desc"] = "Missing macOS Screen Recording or Accessibility permissions on the remote host will cause black screens or unresponsive clicks. Grant them in the host's Settings.",
        ["diag.dev_slow_decode_title"] = "High Local Video Decode Time ({0} ms/frame)",
        ["diag.dev_slow_decode_desc"] = "Your local machine is spending significant time decoding high-res frames; switching to Smooth Anti-Lag Mode lowers resolution and relieves GPU load.",
        ["diag.dev_good_title"] = "Permissions & Hardware Codecs Healthy (Host Cap {0} FPS)",
        ["diag.dev_good_desc"] = "Remote capture/input permissions are ready and local hardware decoding is fast — neither computer is bottlenecking the session.",
        ["diag.dev_legacy_host_title"] = "Local Hardware Decoder Ready (Remote Host on Older Version)",
        ["diag.dev_legacy_host_desc"] = "The remote host is running an older SelfRemote build without deep probe telemetry; updating SelfRemote on the remote host unlocks exact Mbps & permission checks.",
        ["diag.hero_perm_title"] = "Issue Found: Remote Host Needs OS Permissions",
        ["diag.hero_missed_lan_title"] = "Root Cause: Same LAN Yet Routed Over WAN Relay",
        ["diag.hero_jitter_title"] = "Lag Cause Found: Network Jitter Spikes / Packet Loss",
        ["diag.hero_blur_title"] = "Blur Cause Found: Adaptive Resolution Downscaling Active",
        ["diag.hero_relay_title"] = "Routed via Relay — Bandwidth May Limit Peak Clarity",
        ["diag.hero_high_rtt_title"] = "Link Stable, But Cross-Network Latency Is Elevated",
        ["diag.hero_excellent_title"] = "All Clear: Direct High-Speed Link Ready for Crisp 60 FPS!",
        ["diag.hero_excellent_desc"] = "Routing, latency jitter, throughput, and hardware codecs all look great — ideal for both sharp text work and fast interactive control.",
        ["diag.tech_toggle"] = "Show Technical Network & Codec Metrics",
        ["diag.tech_protocol"] = "Protocol & Peer:",
        ["diag.tech_rtt_detail"] = "RTT Min/Avg/Max:",
        ["diag.tech_bw_loss"] = "Downlink & Loss:",
        ["diag.tech_local_env"] = "Local Net Env:",
        ["diag.tech_live_video"] = "Live Video Stream:",
        ["diag.nat_cone"] = "Cone NAT (P2P Friendly)",
        ["diag.nat_symmetric"] = "Symmetric NAT4 (Strict)",
        ["diag.nat_udp_blocked"] = "UDP Restricted/Blocked",
        ["diag.nat_unknown"] = "Unknown",
        ["diag.v6_yes"] = "Public IPv6 Ready",
        ["diag.v6_no"] = "No Public IPv6",
        ["diag.env_local_badge"] = "Local: {0} · {1}",
        ["diag.env_remote_badge"] = "Remote: {0} · {1}",
        ["diag.v6_note_both_missing"] = "Neither side currently has public IPv6",
        ["diag.v6_note_local_missing"] = "Local side lacks public IPv6 (the remote host already has IPv6 — enabling IPv6 on your local router/hotspot will unlock instant direct P2P!)",
        ["diag.v6_note_remote_missing"] = "Remote host lacks public IPv6 (your local network already has IPv6 — enabling IPv6 on the remote router will unlock instant direct P2P!)",
        ["diag.punch_v6_blocked_title"] = "Direct P2P Blocked: Both Have IPv6, But Router Firewall Dropped Inbound UDP",
        ["diag.punch_v6_blocked_desc"] = "Both computers have global IPv6 addresses, yet direct packets were dropped. Usually the remote router/modem's IPv6 SPI firewall blocks inbound UDP 39481–39482, or a local proxy intercepted IPv6.",
        ["diag.punch_udp_blocked_title"] = "Direct P2P Blocked: Firewall or Network Blocked Outbound UDP/STUN",
        ["diag.punch_udp_blocked_desc"] = "{0}, and STUN probing indicates UDP mapping is blocked (common on corporate/campus firewalls or strict VPNs), falling back to HTTPS relay.",
        ["diag.punch_both_sym_title"] = "Direct P2P Failed: Both Sides Behind Strict Symmetric NAT (NAT4)",
        ["diag.punch_both_sym_desc"] = "{0}. Both routers (often optical-modem + secondary router double NAT, mobile hotspots, or strict CGNAT) randomize UDP ports per destination, preventing UDP hole-punching.",
        ["diag.punch_remote_sym_title"] = "Direct P2P Failed: Remote Host Behind Symmetric NAT (NAT4) / Double Router",
        ["diag.punch_remote_sym_desc"] = "{0}. The remote host's router randomizes external UDP ports (common with unbridged ISP modem + Wi-Fi router double NAT or corporate networks).",
        ["diag.punch_local_sym_title"] = "Direct P2P Failed: Local Network Uses Symmetric NAT (NAT4) / Hotspot",
        ["diag.punch_local_sym_desc"] = "{0}. Your local network randomizes external UDP ports (common on mobile hotspots, office Wi-Fi, or double NAT) without end-to-end IPv6.",
        ["diag.punch_cgnat_title"] = "Direct P2P Failed: Missing End-to-End IPv6 & Blocked by ISP CGNAT",
        ["diag.punch_cgnat_desc"] = "{0}. Both networks sit behind ISP CGNAT / strict router firewalls that dropped incoming UDP hole-punch packets. Enable IPv6 or UPnP below.",
        ["diag.proxy_relay_detour_note"] = "Also detected an active local proxy ({0}): if SelfRemote domains aren't set to DIRECT, relay traffic detours through overseas proxy nodes and inflates latency!",
        ["diag.guide_section_title"] = "Direct P2P Router Setup & Proxy Bypass Guide",
        ["diag.guide_toggle_hint"] = "Show Router P2P Guide (IPv6 / UPnP / NAT1) & Proxy Direct Rules (with AI Agent Prompts)",
        ["diag.router_card_title"] = "Router Setup for Direct P2P (Bypass Relay Caps)",
        ["diag.router_card_sub"] = "Enabling end-to-end IPv6 or relaxing NAT on either router unlocks full-speed direct P2P:",
        ["diag.router_tip_1"] = "1. Enable Native IPv6 (Easiest, no public IPv4 needed): Turn on IPv6 on both routers. If both sides already have IPv6 yet still use Relay, disable the remote router's strict \"IPv6 SPI Firewall\" or allow inbound UDP 39481–39482.",
        ["diag.router_tip_2"] = "2. Enable UPnP: Turn on UPnP in the remote router's Advanced / Port Forwarding settings so SelfRemote can automatically map its UDP port.",
        ["diag.router_tip_3"] = "3. Bridge ISP Modem & Enable Full Cone NAT (NAT1): Double NAT (ISP modem + Wi-Fi router both routing) breaks hole-punching. Put the ISP modem in Bridge Mode and enable Full Cone NAT / NAT1 on your router.",
        ["diag.router_tip_4"] = "4. Port Forwarding or DMZ (if you have public IPv4): Forward external UDP 39481 & UDP 39482 to the remote computer's LAN IP (safer than full DMZ, though DMZ also works).",
        ["diag.btn_copy_router_ai"] = "Copy Router AI Agent Prompt",
        ["diag.router_ai_hint"] = "Paste into an AI Agent (ChatGPT, Doubao, WorkBuddy, etc.) with your modem/router model or admin screenshot — desktop agents can also inspect local gateway/UPnP state directly.",
        ["diag.proxy_card_title"] = "Proxy / VPN Direct-Routing Guide (Bypass TUN & Overseas Detours)",
        ["diag.proxy_detected_badge"] = "Active Local Proxy/TUN: {0}",
        ["diag.open_direct_interface"] = "Review physical adapter settings",
        ["diag.proxy_card_desc"] = "If you prefer to adjust proxy routing manually, you can use these example rules.",
        ["diag.btn_copy_proxy_rules"] = "Copy Direct Rules",
        ["diag.btn_copy_proxy_ai"] = "Copy Proxy AI Agent Prompt",
        ["diag.proxy_ai_hint"] = "Paste into an AI Agent (WorkBuddy, ChatGPT, Doubao, etc.): a desktop agent can automatically locate and update your proxy config file, or guide you step by step.",
        ["diag.router_ai_prompt_tpl"] = "I want to optimize my SelfRemote remote desktop connection to achieve direct P2P instead of falling back to a relay server.\nLink Check Diagnostics:\n- Local client network: {0}\n- Remote host ({1}) network: {2}\n- Hole-punching failure cause: {3}\n- SelfRemote ports: UDP 39481 (Direct QUIC) and UDP 39482 (WAN P2P Hole-Punching)\n\nPlease help me configure this:\n- If you are a desktop/browser AI Agent (e.g. WorkBuddy, Cursor, Antigravity): first inspect my local IPv6 address, default gateway, and UPnP state, or help locate the exact settings once I open my router admin page.\n- If you are a conversational AI assistant (e.g. ChatGPT, Doubao): based on the modem/router model or screenshot I share next, walk me step by step through:\n  1. Enabling native IPv6 and allowing inbound UDP 39481–39482 through the IPv6 SPI firewall;\n  2. Enabling UPnP and Full Cone NAT (NAT1) if available;\n  3. Resolving Double NAT (ISP modem bridge mode) or forwarding UDP 39481–39482 / DMZ on public IPv4.",
        ["diag.proxy_ai_prompt_tpl"] = "I am running the SelfRemote remote desktop app on {0} alongside a proxy/VPN client (detected: {1}), which blocks UDP P2P hole-punching or detours relay traffic through overseas proxy nodes.\nAll SelfRemote traffic below should be routed via DIRECT and excluded from TUN Fake-IP interception:\n- Process names for DIRECT: {2}\n- Domains for DIRECT: {3}\n- STUN domains for DIRECT: {4}\n- Direct UDP ports: 39481, 39482\n\nPlease help configure this:\n- If you are a desktop AI Agent with local file access (e.g. WorkBuddy, Cursor, Antigravity): detect which proxy client (Clash Verge, Mihomo, Surge, Sing-box, v2rayN, etc.) is installed/running, back up the active profile/mixin config, add these DIRECT and Fake-IP bypass rules directly, and help reload the config.\n- If you are a conversational AI assistant (e.g. ChatGPT, Doubao): ask which proxy app I use (or read the config I paste next) and give clear GUI steps plus ready-to-paste rules.",
        ["proxy.phone_screen_off_tip"] = "Turn Off Phone Screen (LAN Power Saving)",
        ["proxy.phone_screen_wake_tip"] = "Phone Screen Is Off · Click to Wake",
        ["proxy.phone_screen_off_lan_only_tip"] = "Phone Screen-Off Is Available on Physical LAN Only",
        ["proxy.phone_screen_off_disabled_host_tip"] = "Enable \"Allow Screen-Off on LAN\" on the Phone First",
        ["reconnect.window_title"] = "Reconnecting to {0}…",
        ["reconnect.suspended_idle"] = "Paused after 5 min screen-off, resuming on wake…",
        ["log.ctrl_screen_off_keepalive"] = "[Client] Display off/locked: keeping remote sessions alive for 5 min",
        ["log.ctrl_screen_off_timeout"] = "[{0}] Screen off for 5 min: suspended connection (will auto-reconnect on wake)",
        ["log.ctrl_auto_reconnect"] = "[{0}] Auto-reconnecting and restoring remote windows…",
        ["assist.more"] = "More",
        ["assist.screen"] = "Screen",
        ["assist.screen_tip"] = "Show another screen of this computer",
        ["assist.screen_main"] = "(main screen)",
        ["assist.draw"] = "Draw",
        ["assist.draw_tip"] = "Draw on the other screen to explain something",
        ["assist.draw_hint"] = "Drawing is on. The line fades by itself. Esc ends it.",
        ["assist.chat"] = "Chat",
        ["assist.chat_tip"] = "Write to the person at the other computer",
        ["assist.chat_new"] = "New message in the chat.",
        ["assist.chat_title"] = "Chat – {0}",
        ["assist.chat_empty"] = "Nothing written yet. Messages are gone when the connection ends.",
        ["assist.chat_input"] = "Message",
        ["assist.chat_send"] = "Send",
        ["assist.info"] = "PC info",
        ["assist.info_title"] = "PC info – {0}",
        ["assist.info_system"] = "System",
        ["assist.info_name"] = "Name",
        ["assist.info_processor"] = "Processor",
        ["assist.info_memory"] = "Memory",
        ["assist.info_disks"] = "Drives",
        ["assist.info_running"] = "Running for",
        ["assist.info_free"] = "{0} free of {1}",
        ["assist.running_hours"] = "{0} h {1} min",
        ["assist.running_day"] = "{0} day {1} h",
        ["assist.running_days"] = "{0} days {1} h",
        ["assist.shot"] = "Screenshot",
        ["assist.shot_saved"] = "Screenshot saved: {0}",
        ["assist.shot_failed"] = "The screenshot could not be saved.",
        ["assist.restart"] = "Restart",
        ["assist.restart_confirm"] = "Restart “{0}”? Unsaved work there can be lost.",
        ["assist.restart_wait"] = "The computer is restarting. As soon as the person has signed in, they will be asked again.",
        ["assist.restart_plain"] = "The computer is restarting.",
        ["assist.restart_gone"] = "The computer did not come back. Ask for the new number and connect again.",
        ["assist.elevate"] = "Ask for admin rights",
        ["assist.elevated"] = "Admin rights are on. You can now click in Windows prompts too.",
        ["assist.elevated_on"] = "Admin rights are on",
        ["assist.waiting"] = "The person is being asked.",
        ["assist.denied"] = "The person said no.",
        ["assist.busy"] = "Another question is still open.",
        ["assist.failed"] = "That did not work.",
        ["assist.unsupported"] = "The other computer cannot do that.",
        ["assist.wake"] = "Wake up",
        ["assist.wake_tip"] = "Switch this computer on over the network",
        ["assist.wake_sent"] = "Wake-up call sent. It only works in the same network as the computer and can take a minute.",
        ["assist.wake_failed"] = "The wake-up call could not be sent.",
    };
}
