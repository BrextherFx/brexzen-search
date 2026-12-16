package com.brexther.brexsearch.core

import com.brexther.brexsearch.model.AppSettings
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.BrowserTab
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.nio.charset.StandardCharsets
import java.util.UUID

/**
 * Abstract bridge exposing live Android browser tabs, WebView JS evaluation, Ad Shield stats,
 * and system/ADB remote debugging telemetry to the local Model Context Protocol (MCP) server.
 */
interface McpBrowserBridge {
    fun appVersion(): String
    fun processId(): Int
    fun getSettings(): AppSettings
    fun getSpaces(): List<BrowserSpace>
    fun getTabs(): List<BrowserTab>
    fun activeSpaceId(): String
    fun activeTabId(): String?
    fun openTab(url: String, spaceId: String?, activate: Boolean): BrowserTab
    fun navigateTab(tabId: String?, url: String): Result<BrowserTab>
    fun closeTab(tabId: String): Boolean
    suspend fun readPage(tabId: String?): Result<JsonObject>
    suspend fun executeJs(tabId: String?, script: String): Result<String>
    fun systemEnvironment(): JsonObject
}

/**
 * Lightweight, pure-Kotlin HTTP/1.1 + MCP (2024-11-05) JSON-RPC 2.0 server bound strictly
 * to `127.0.0.1` so on-device AI tools or desktop AI agents over `adb forward` can inspect
 * tabs, run DOM/JS checks, and query remote WebView DevTools coordinates.
 */
class McpHttpServer(
    private val bridge: McpBrowserBridge,
    private val onStatusChange: (listeningPort: Int?, error: String?, requestDelta: Long) -> Unit,
) {
    private var serverSocket: ServerSocket? = null
    private var acceptJob: Job? = null

    @Volatile
    var listeningPort: Int? = null
        private set

    fun start(scope: CoroutineScope, port: Int) {
        stop()
        val targetPort = if (port == 0) 0 else port.coerceIn(1024, 65535)
        acceptJob = scope.launch(Dispatchers.IO) {
            try {
                val ss = ServerSocket(targetPort, 16, InetAddress.getByName("127.0.0.1"))
                serverSocket = ss
                val actualPort = ss.localPort
                listeningPort = actualPort
                onStatusChange(actualPort, null, 0L)

                while (isActive && !ss.isClosed) {
                    val client = runCatching { ss.accept() }.getOrNull() ?: break
                    launch(Dispatchers.IO) {
                        handleClient(client, actualPort)
                    }
                }
            } catch (t: Throwable) {
                listeningPort = null
                onStatusChange(null, t.message ?: "Unable to bind 127.0.0.1:$targetPort", 0L)
            }
        }
    }

    fun stop() {
        listeningPort = null
        runCatching { serverSocket?.close() }
        serverSocket = null
        acceptJob?.cancel()
        acceptJob = null
        onStatusChange(null, null, 0L)
    }

    private fun handleClient(socket: Socket, port: Int) {
        socket.use { sock ->
            sock.soTimeout = 10_000
            val input = BufferedInputStream(sock.getInputStream())
            val req = readHttpRequest(input) ?: return

            val origin = req.headers["origin"]
            if (origin != null && !isLoopbackOrigin(origin)) {
                writeHttp(
                    sock,
                    403,
                    "Forbidden",
                    "application/json",
                    """{"error":"Forbidden non-loopback Origin header"}""",
                )
                return
            }

            if (req.method == "OPTIONS") {
                writeHttp(sock, 204, "No Content", "text/plain", "")
                return
            }

            val path = req.target.substringBefore('?')
            val settings = bridge.getSettings()
            if (path != "/health" && settings.mcpRequireAuth && settings.mcpAuthToken.isNotBlank()) {
                val auth = req.headers["authorization"].orEmpty()
                val provided = auth.removePrefix("Bearer ").removePrefix("bearer ").trim()
                if (!constantTimeEquals(provided, settings.mcpAuthToken.trim())) {
                    writeHttp(
                        sock,
                        401,
                        "Unauthorized",
                        "application/json",
                        """{"error":"Unauthorized: missing or invalid Bearer token"}""",
                    )
                    return
                }
            }

            when {
                req.method == "GET" && (path == "/health" || path == "/" || path == "/json") -> {
                    val info = buildDebugInfo(bridge, port).toString()
                    writeHttp(sock, 200, "OK", "application/json", info)
                }
                req.method == "POST" && (path == "/mcp" || path == "/message") -> {
                    onStatusChange(port, null, 1L)
                    val out = runBlocking { processJsonRpcPayload(req.body, bridge, port) }
                    if (out == null) {
                        writeHttp(sock, 202, "Accepted", "application/json", "")
                    } else {
                        writeHttp(sock, 200, "OK", "application/json", out)
                    }
                }
                else -> {
                    writeHttp(
                        sock,
                        404,
                        "Not Found",
                        "application/json",
                        """{"error":"Not found","endpoints":["/mcp","/health","/json"]}""",
                    )
                }
            }
        }
    }

    companion object {
        const val MCP_PROTOCOL_VERSION = "2024-11-05"
        private val json = Json { ignoreUnknownKeys = true }

        fun generateToken(): String =
            (UUID.randomUUID().toString().replace("-", "") + UUID.randomUUID().toString().replace("-", "")).take(32)

        fun constantTimeEquals(a: String, b: String): Boolean {
            if (a.length != b.length) return false
            var diff = 0
            for (i in a.indices) {
                diff = diff or (a[i].code xor b[i].code)
            }
            return diff == 0
        }

        fun isLoopbackOrigin(origin: String): Boolean {
            val trimmed = origin.trim().lowercase()
            if (trimmed.isEmpty()) return true
            return trimmed.startsWith("http://127.0.0.1") ||
                trimmed.startsWith("http://localhost") ||
                trimmed.startsWith("http://[::1]")
        }

        suspend fun processJsonRpcPayload(
            rawBody: String,
            bridge: McpBrowserBridge,
            port: Int?,
        ): String? {
            val parsed = runCatching { json.parseToJsonElement(rawBody.trim()) }.getOrNull()
                ?: return jsonRpcError(null, -32700, "Invalid JSON-RPC payload").toString()

            return if (parsed is JsonArray) {
                val results = parsed.mapNotNull { el ->
                    (el as? JsonObject)?.let { handleSingleJsonRpc(it, bridge, port) }
                }
                JsonArray(results).toString()
            } else if (parsed is JsonObject) {
                handleSingleJsonRpc(parsed, bridge, port)?.toString()
            } else {
                jsonRpcError(null, -32600, "Invalid Request").toString()
            }
        }

        suspend fun handleSingleJsonRpc(
            req: JsonObject,
            bridge: McpBrowserBridge,
            port: Int?,
        ): JsonObject? {
            val id = req["id"]?.takeUnless { it is JsonNull }
            val method = req["method"]?.jsonPrimitive?.content.orEmpty()
            val params = req["params"] as? JsonObject ?: JsonObject(emptyMap())

            if (method == "notifications/initialized" || method == "notifications/cancelled") {
                return null
            }

            return when (method) {
                "initialize" -> jsonRpcOk(
                    id,
                    buildJsonObject {
                        put("protocolVersion", MCP_PROTOCOL_VERSION)
                        put("capabilities", buildJsonObject {
                            put("tools", buildJsonObject { put("listChanged", false) })
                            put("resources", buildJsonObject {
                                put("subscribe", false)
                                put("listChanged", false)
                            })
                        })
                        put("serverInfo", buildJsonObject {
                            put("name", "brexzen-search-android")
                            put("version", bridge.appVersion())
                        })
                    },
                )
                "ping" -> jsonRpcOk(id, buildJsonObject {})
                "tools/list" -> jsonRpcOk(
                    id,
                    buildJsonObject {
                        put("tools", mcpToolSchemas())
                    },
                )
                "resources/list" -> jsonRpcOk(
                    id,
                    buildJsonObject {
                        put("resources", buildJsonArray {
                            add(buildJsonObject {
                                put("uri", "brex://tabs")
                                put("name", "Android Browser Spaces & Tabs")
                                put("mimeType", "application/json")
                            })
                            add(buildJsonObject {
                                put("uri", "brex://debug")
                                put("name", "Android WebView Remote Debugging & MCP Status")
                                put("mimeType", "application/json")
                            })
                            add(buildJsonObject {
                                put("uri", "brex://system")
                                put("name", "Android Device Environment")
                                put("mimeType", "application/json")
                            })
                        })
                    },
                )
                "resources/read" -> {
                    val uri = params["uri"]?.jsonPrimitive?.content.orEmpty()
                    val payload = when (uri) {
                        "brex://tabs" -> collectTabsJson(bridge, null).toString()
                        "brex://debug" -> buildDebugInfo(bridge, port).toString()
                        "brex://system" -> bridge.systemEnvironment().toString()
                        else -> return jsonRpcError(id, -32602, "Unknown resource URI: $uri")
                    }
                    jsonRpcOk(
                        id,
                        buildJsonObject {
                            put("contents", buildJsonArray {
                                add(buildJsonObject {
                                    put("uri", uri)
                                    put("mimeType", "application/json")
                                    put("text", payload)
                                })
                            })
                        },
                    )
                }
                "tools/call" -> {
                    val name = params["name"]?.jsonPrimitive?.content.orEmpty()
                    val args = params["arguments"] as? JsonObject ?: JsonObject(emptyMap())
                    val (ok, resultEl) = executeTool(bridge, port, name, args)
                    val text = when (resultEl) {
                        is JsonPrimitive -> if (resultEl.isString) resultEl.content else resultEl.toString()
                        else -> resultEl.toString()
                    }
                    jsonRpcOk(
                        id,
                        buildJsonObject {
                            put("content", buildJsonArray {
                                add(buildJsonObject {
                                    put("type", "text")
                                    put("text", text)
                                })
                            })
                            put("isError", !ok)
                        },
                    )
                }
                else -> jsonRpcError(id, -32601, "Method not found: $method")
            }
        }

        private suspend fun executeTool(
            bridge: McpBrowserBridge,
            port: Int?,
            name: String,
            args: JsonObject,
        ): Pair<Boolean, JsonElement> {
            return when (name) {
                "browser_list_tabs" -> {
                    val spaceFilter = args["spaceId"]?.jsonPrimitive?.content
                    true to collectTabsJson(bridge, spaceFilter)
                }
                "browser_open_tab" -> {
                    val url = args["url"]?.jsonPrimitive?.content?.trim().orEmpty()
                    if (url.isEmpty()) {
                        false to JsonPrimitive("Parameter 'url' is required.")
                    } else {
                        val sid = args["spaceId"]?.jsonPrimitive?.content
                        val activate = args["activate"]?.jsonPrimitive?.booleanOrNull ?: true
                        val tab = bridge.openTab(url, sid, activate)
                        true to buildJsonObject {
                            put("tabId", tab.id)
                            put("spaceId", tab.spaceId)
                            put("url", tab.url)
                            put("activated", activate)
                        }
                    }
                }
                "browser_navigate" -> {
                    val url = args["url"]?.jsonPrimitive?.content?.trim().orEmpty()
                    if (url.isEmpty()) {
                        false to JsonPrimitive("Parameter 'url' is required.")
                    } else {
                        val tid = args["tabId"]?.jsonPrimitive?.content
                        bridge.navigateTab(tid, url).fold(
                            onSuccess = { tab ->
                                true to buildJsonObject {
                                    put("tabId", tab.id)
                                    put("url", tab.url)
                                }
                            },
                            onFailure = { err -> false to JsonPrimitive(err.message ?: "Navigation failed") },
                        )
                    }
                }
                "browser_close_tab" -> {
                    val tid = args["tabId"]?.jsonPrimitive?.content.orEmpty()
                    if (tid.isEmpty()) {
                        false to JsonPrimitive("Parameter 'tabId' is required.")
                    } else {
                        val closed = bridge.closeTab(tid)
                        closed to buildJsonObject { put("closed", closed); put("tabId", tid) }
                    }
                }
                "browser_read_page" -> {
                    val tid = args["tabId"]?.jsonPrimitive?.content
                    bridge.readPage(tid).fold(
                        onSuccess = { snap -> true to snap },
                        onFailure = { err -> false to JsonPrimitive(err.message ?: "Failed to read page") },
                    )
                }
                "browser_execute_js" -> {
                    val script = args["script"]?.jsonPrimitive?.content
                    if (script.isNullOrEmpty()) {
                        false to JsonPrimitive("Parameter 'script' is required.")
                    } else {
                        val tid = args["tabId"]?.jsonPrimitive?.content
                        bridge.executeJs(tid, script).fold(
                            onSuccess = { raw ->
                                val parsed = runCatching { json.parseToJsonElement(raw) }.getOrElse { JsonPrimitive(raw) }
                                true to buildJsonObject { put("result", parsed) }
                            },
                            onFailure = { err -> false to JsonPrimitive(err.message ?: "JS execution failed") },
                        )
                    }
                }
                "browser_shield_stats" -> {
                    val s = bridge.getSettings()
                    true to buildJsonObject {
                        put("shieldLevel", s.shieldLevel.name)
                        put("httpsFirst", s.httpsFirst)
                        put("stripClickTrackers", s.stripClickTrackers)
                        put("sendGpcHeader", s.sendGpcHeader)
                        put("totalBlockedLifetime", s.totalBlockedLifetime)
                        put("estimatedBytesSaved", s.estimatedBytesSaved)
                        put("whitelistedHostsCount", s.whitelistedHosts.size)
                        put("customBlockedDomainsCount", s.customBlockedDomains.size)
                    }
                }
                "browser_get_debug_info" -> true to buildDebugInfo(bridge, port)
                "system_get_environment" -> true to bridge.systemEnvironment()
                else -> false to JsonPrimitive("Unknown MCP tool '$name'.")
            }
        }

        private fun collectTabsJson(bridge: McpBrowserBridge, spaceFilter: String?): JsonObject {
            val activeSpace = bridge.activeSpaceId()
            val activeTab = bridge.activeTabId()
            val spaces = bridge.getSpaces()
                .filter { !it.isPrivate && (spaceFilter == null || it.id == spaceFilter) }
            val tabs = bridge.getTabs()
                .filter { !it.isPrivate && (spaceFilter == null || it.spaceId == spaceFilter) }
            return buildJsonObject {
                put("activeSpaceId", activeSpace)
                put("activeTabId", activeTab)
                put("spaces", buildJsonArray {
                    spaces.forEach { sp ->
                        add(buildJsonObject {
                            put("id", sp.id)
                            put("name", sp.name)
                            put("accentHex", sp.accentHex)
                            put("active", sp.id == activeSpace)
                        })
                    }
                })
                put("tabs", buildJsonArray {
                    tabs.forEach { t ->
                        add(buildJsonObject {
                            put("id", t.id)
                            put("spaceId", t.spaceId)
                            put("url", t.url)
                            put("title", t.title)
                            put("isActive", t.id == activeTab)
                            put("isPinned", t.isPinned)
                            put("isSleeping", t.isSleeping)
                        })
                    }
                })
            }
        }

        fun buildDebugInfo(bridge: McpBrowserBridge, port: Int?): JsonObject {
            val s = bridge.getSettings()
            val pid = bridge.processId()
            val mcpPort = port ?: if (s.mcpServerEnabled) s.mcpPort else null
            val devtoolsSocket = "webview_devtools_remote_$pid"
            return buildJsonObject {
                put("status", "ok")
                put("server", "brexzen-search-android-mcp")
                put("version", bridge.appVersion())
                put("platform", "android")
                put("pid", pid)
                put("mcp", buildJsonObject {
                    put("enabled", s.mcpServerEnabled)
                    put("listeningPort", mcpPort)
                    put("endpoint", mcpPort?.let { "http://127.0.0.1:$it/mcp" })
                    put("requireAuth", s.mcpRequireAuth)
                })
                put("remoteDebugging", buildJsonObject {
                    put("enabled", s.remoteDebuggingEnabled)
                    put("devtoolsSocket", devtoolsSocket)
                    put("adbForwardMcpCommand", "adb forward tcp:${mcpPort ?: s.mcpPort} tcp:${mcpPort ?: s.mcpPort}")
                    put("adbForwardDevToolsCommand", "adb forward tcp:9222 localabstract:$devtoolsSocket")
                    put("chromeInspectUrl", "chrome://inspect/#devices")
                })
                put("tabsCount", bridge.getTabs().count { !it.isPrivate })
            }
        }

        fun mcpToolSchemas(): JsonArray = buildJsonArray {
            fun addTool(name: String, description: String, props: JsonObject, required: List<String> = emptyList()) {
                add(buildJsonObject {
                    put("name", name)
                    put("description", description)
                    put("inputSchema", buildJsonObject {
                        put("type", "object")
                        if (required.isNotEmpty()) {
                            put("required", JsonArray(required.map { JsonPrimitive(it) }))
                        }
                        put("properties", props)
                    })
                })
            }

            addTool(
                "browser_list_tabs",
                "List open non-private workspaces and tabs on Android.",
                buildJsonObject {
                    put("spaceId", buildJsonObject { put("type", "string") })
                },
            )
            addTool(
                "browser_open_tab",
                "Open a new browser tab on Android and load the specified URL.",
                buildJsonObject {
                    put("url", buildJsonObject { put("type", "string") })
                    put("spaceId", buildJsonObject { put("type", "string") })
                    put("activate", buildJsonObject { put("type", "boolean") })
                },
                required = listOf("url"),
            )
            addTool(
                "browser_navigate",
                "Navigate an Android tab (or active tab) to a URL.",
                buildJsonObject {
                    put("tabId", buildJsonObject { put("type", "string") })
                    put("url", buildJsonObject { put("type", "string") })
                },
                required = listOf("url"),
            )
            addTool(
                "browser_close_tab",
                "Close a specific non-private Android browser tab.",
                buildJsonObject {
                    put("tabId", buildJsonObject { put("type", "string") })
                },
                required = listOf("tabId"),
            )
            addTool(
                "browser_read_page",
                "Extract URL, title, and readable page text from the live Android WebView.",
                buildJsonObject {
                    put("tabId", buildJsonObject { put("type", "string") })
                },
            )
            addTool(
                "browser_execute_js",
                "Evaluate JavaScript inside a live Android WebView tab and return JSON result.",
                buildJsonObject {
                    put("tabId", buildJsonObject { put("type", "string") })
                    put("script", buildJsonObject { put("type", "string") })
                },
                required = listOf("script"),
            )
            addTool(
                "browser_shield_stats",
                "Inspect Ad Shield stats, HTTPS-First, tracker removal, and GPC state on Android.",
                JsonObject(emptyMap()),
            )
            addTool(
                "browser_get_debug_info",
                "Get Android MCP endpoint, WebView remote debugging status, PID socket, and ADB forward commands.",
                JsonObject(emptyMap()),
            )
            addTool(
                "system_get_environment",
                "Get Android SDK version, device hardware info, storage capacity, and battery status.",
                JsonObject(emptyMap()),
            )
        }

        private fun jsonRpcOk(id: JsonElement?, result: JsonObject): JsonObject = buildJsonObject {
            put("jsonrpc", "2.0")
            put("id", id ?: JsonNull)
            put("result", result)
        }

        private fun jsonRpcError(id: JsonElement?, code: Int, message: String): JsonObject = buildJsonObject {
            put("jsonrpc", "2.0")
            put("id", id ?: JsonNull)
            put("error", buildJsonObject {
                put("code", code)
                put("message", message)
            })
        }

        private data class RawHttpRequest(
            val method: String,
            val target: String,
            val headers: Map<String, String>,
            val body: String,
        )

        private fun readHttpRequest(input: BufferedInputStream): RawHttpRequest? {
            val headerBuf = ByteArrayOutputStream()
            var state = 0
            while (headerBuf.size() < 32_768) {
                val b = input.read()
                if (b == -1) return null
                headerBuf.write(b)
                state = when (state) {
                    0 -> if (b == '\r'.code) 1 else 0
                    1 -> if (b == '\n'.code) 2 else if (b == '\r'.code) 1 else 0
                    2 -> if (b == '\r'.code) 3 else 0
                    3 -> if (b == '\n'.code) break else 0
                    else -> 0
                }
            }

            val headerStr = headerBuf.toByteArray().toString(StandardCharsets.UTF_8)
                .trimEnd('\r', '\n')
            val lines = headerStr.split("\r\n")
            if (lines.isEmpty()) return null
            val firstParts = lines[0].split(' ', limit = 3)
            val method = firstParts.getOrNull(0)?.uppercase().orEmpty()
            val target = firstParts.getOrNull(1) ?: "/"

            val headers = HashMap<String, String>()
            for (i in 1 until lines.size) {
                val idx = lines[i].indexOf(':')
                if (idx > 0) {
                    headers[lines[i].substring(0, idx).trim().lowercase()] =
                        lines[i].substring(idx + 1).trim()
                }
            }

            val contentLen = (headers["content-length"]?.toIntOrNull() ?: 0).coerceIn(0, 1024 * 1024)
            val bodyBytes = ByteArray(contentLen)
            var read = 0
            while (read < contentLen) {
                val n = input.read(bodyBytes, read, contentLen - read)
                if (n <= 0) break
                read += n
            }

            return RawHttpRequest(
                method = method,
                target = target,
                headers = headers,
                body = String(bodyBytes, 0, read, StandardCharsets.UTF_8),
            )
        }

        private fun writeHttp(
            sock: Socket,
            status: Int,
            reason: String,
            contentType: String,
            body: String,
        ) {
            val bytes = body.toByteArray(StandardCharsets.UTF_8)
            val hdr = buildString {
                append("HTTP/1.1 ").append(status).append(' ').append(reason).append("\r\n")
                append("Content-Type: ").append(contentType).append("\r\n")
                append("Content-Length: ").append(bytes.size).append("\r\n")
                append("Access-Control-Allow-Origin: http://127.0.0.1\r\n")
                append("Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n")
                append("Access-Control-Allow-Headers: Content-Type, Authorization, Mcp-Session-Id\r\n")
                append("Cache-Control: no-store\r\n")
                append("Connection: close\r\n\r\n")
            }
            val out = sock.getOutputStream()
            out.write(hdr.toByteArray(StandardCharsets.US_ASCII))
            if (bytes.isNotEmpty()) {
                out.write(bytes)
            }
            out.flush()
        }
    }
}
