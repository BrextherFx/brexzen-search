package com.brexther.brexsearch

import com.brexther.brexsearch.core.McpBrowserBridge
import com.brexther.brexsearch.core.McpHttpServer
import com.brexther.brexsearch.model.AppSettings
import com.brexther.brexsearch.model.BrowserSpace
import com.brexther.brexsearch.model.BrowserTab
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.HttpURLConnection
import java.net.URL

class McpServerTests {

    private fun fakeBridge(settings: AppSettings = AppSettings(mcpServerEnabled = true, mcpRequireAuth = true, mcpAuthToken = "tok-123")): McpBrowserBridge {
        val spaces = listOf(BrowserSpace(id = "personal", name = "Personal"))
        val tabs = mutableListOf(
            BrowserTab(id = "tab-1", spaceId = "personal", title = "Example", url = "https://example.com"),
        )
        return object : McpBrowserBridge {
            override fun appVersion(): String = "1.0.49"
            override fun processId(): Int = 4242
            override fun getSettings(): AppSettings = settings
            override fun getSpaces(): List<BrowserSpace> = spaces
            override fun getTabs(): List<BrowserTab> = tabs
            override fun activeSpaceId(): String = "personal"
            override fun activeTabId(): String = tabs.first().id
            override fun openTab(url: String, spaceId: String?, activate: Boolean): BrowserTab {
                val created = BrowserTab(id = "tab-2", spaceId = spaceId ?: "personal", title = "New", url = url)
                tabs += created
                return created
            }
            override fun navigateTab(tabId: String?, url: String): Result<BrowserTab> =
                Result.success(tabs.first().copy(url = url))
            override fun closeTab(tabId: String): Boolean = tabs.removeIf { it.id == tabId }
            override suspend fun readPage(tabId: String?): Result<JsonObject> =
                Result.success(buildJsonObject { put("title", "Example"); put("url", "https://example.com"); put("text", "Hello world") })
            override suspend fun executeJs(tabId: String?, script: String): Result<String> =
                Result.success("42")
            override fun systemEnvironment(): JsonObject =
                buildJsonObject { put("platform", "android"); put("sdkInt", 35) }
        }
    }

    @Test
    fun mcpJsonRpcInitializeToolsAndDebugInfoWork() = runBlocking {
        val bridge = fakeBridge()
        val initRaw = McpHttpServer.processJsonRpcPayload(
            """{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}""",
            bridge,
            9229,
        )!!
        val initObj = Json.parseToJsonElement(initRaw).jsonObject
        assertEquals(McpHttpServer.MCP_PROTOCOL_VERSION, initObj["result"]!!.jsonObject["protocolVersion"]!!.jsonPrimitive.content)

        val listRaw = McpHttpServer.processJsonRpcPayload(
            """{"jsonrpc":"2.0","id":2,"method":"tools/list"}""",
            bridge,
            9229,
        )!!
        val tools = Json.parseToJsonElement(listRaw).jsonObject["result"]!!.jsonObject["tools"]!!.jsonArray
        assertTrue(tools.any { it.jsonObject["name"]!!.jsonPrimitive.content == "browser_execute_js" })
        assertTrue(tools.any { it.jsonObject["name"]!!.jsonPrimitive.content == "browser_get_debug_info" })

        val jsRaw = McpHttpServer.processJsonRpcPayload(
            """{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"browser_execute_js","arguments":{"script":"21*2"}}}""",
            bridge,
            9229,
        )!!
        val jsResult = Json.parseToJsonElement(jsRaw).jsonObject["result"]!!.jsonObject
        assertFalse(jsResult["isError"]!!.jsonPrimitive.boolean)
        assertTrue(jsResult["content"]!!.jsonArray[0].jsonObject["text"]!!.jsonPrimitive.content.contains("42"))
    }

    @Test
    fun mcpHttpServerEnforcesBearerAuthAndServesJsonRpcOnLoopback() {
        val bridge = fakeBridge(AppSettings(mcpServerEnabled = true, mcpRequireAuth = true, mcpAuthToken = "secret-android-mcp"))
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        var boundPort: Int? = null
        val server = McpHttpServer(bridge) { port, _, _ ->
            if (port != null) boundPort = port
        }
        server.start(scope, 0)
        try {
            var waited = 0
            while (boundPort == null && waited < 40) {
                Thread.sleep(25)
                waited++
            }
            val port = requireNotNull(boundPort) { "Expected ephemeral loopback port to bind" }

            // 1. /health works openly on loopback
            val healthConn = URL("http://127.0.0.1:$port/health").openConnection() as HttpURLConnection
            assertEquals(200, healthConn.responseCode)
            val healthBody = healthConn.inputStream.bufferedReader().readText()
            assertTrue(healthBody.contains("webview_devtools_remote_4242"))
            healthConn.disconnect()

            // 2. Unauthorized /mcp POST returns 401
            val unauth = (URL("http://127.0.0.1:$port/mcp").openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                doOutput = true
                setRequestProperty("Content-Type", "application/json")
                outputStream.write("""{"jsonrpc":"2.0","id":1,"method":"ping"}""".toByteArray())
            }
            assertEquals(401, unauth.responseCode)
            unauth.disconnect()

            // 3. Authorized /mcp POST returns 200 JSON-RPC
            val authed = (URL("http://127.0.0.1:$port/mcp").openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                doOutput = true
                setRequestProperty("Content-Type", "application/json")
                setRequestProperty("Authorization", "Bearer secret-android-mcp")
                outputStream.write("""{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"browser_get_debug_info","arguments":{}}}""".toByteArray())
            }
            assertEquals(200, authed.responseCode)
            val okText = authed.inputStream.bufferedReader().readText()
            assertTrue(okText.contains("adb forward tcp:$port tcp:$port"))
            authed.disconnect()

            // 4. Reject spoofed loopback subdomain Origin and enforce Content-Type: application/json
            assertFalse(McpHttpServer.isLoopbackOrigin("http://127.0.0.1.evil.com"))
            assertTrue(McpHttpServer.isLoopbackOrigin("http://localhost:5173"))
            assertTrue(AppSettings().mcpRequireAuth)

            val badBatch = (URL("http://127.0.0.1:$port/mcp").openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                doOutput = true
                setRequestProperty("Content-Type", "application/json")
                setRequestProperty("Authorization", "Bearer secret-android-mcp")
                outputStream.write("[]".toByteArray())
            }
            assertEquals(400, badBatch.responseCode)
            badBatch.disconnect()
        } finally {
            server.stop()
            scope.cancel()
        }
    }
}
