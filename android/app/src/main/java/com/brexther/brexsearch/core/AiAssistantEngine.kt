package com.brexther.brexsearch.core

import com.brexther.brexsearch.model.AiProviderKind
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

data class AiReplyResult(
    val content: String,
    val providerLabel: String,
    val isError: Boolean = false,
)

object AiAssistantEngine {

    fun analyzeLocally(
        prompt: String,
        pageTitle: String,
        pageUrl: String,
        extractedBody: String,
    ): AiReplyResult {
        val text = extractedBody.trim()
        val cleanTitle = pageTitle.ifBlank { UrlClassifier.extractHost(pageUrl).ifBlank { "Current Page" } }
        val words = text.split(Regex("\\s+")).filter { it.isNotBlank() }
        val wordCount = words.size
        val readMinutes = ((wordCount + 199) / 200).coerceAtLeast(1)

        if (text.isBlank()) {
            return AiReplyResult(
                content = buildString {
                    appendLine("Offline Brexzen Search Analyzer — $cleanTitle")
                    appendLine()
                    if (pageUrl.startsWith("brex://home")) {
                        appendLine("You're on the Home workspace. Open any website first to summarize articles, extract takeaways, or run a cloud model like Gemini / OpenAI / Claude.")
                    } else {
                        appendLine("No readable article text was extracted from this page yet. Try reloading or switching to an article page.")
                    }
                },
                providerLabel = "Local Offline Analyzer",
            )
        }

        val sentences = text
            .split(Regex("(?<=[.!?])\\s+|\\n+"))
            .map { it.trim() }
            .filter { it.length > 28 }
            .distinct()

        val qTokens = prompt.lowercase()
            .split(Regex("[^a-z0-9]+"))
            .filter { it.length > 3 }
            .toSet()

        val scored = if (qTokens.isNotEmpty() && !prompt.lowercase().contains("summar")) {
            sentences.sortedByDescending { s ->
                val low = s.lowercase()
                qTokens.count { low.contains(it) }
            }
        } else {
            sentences
        }

        val bullets = scored.take(5)
        val summary = buildString {
            appendLine("**$cleanTitle**")
            appendLine("~${wordCount} words extracted • ~${readMinutes} min read")
            appendLine()
            if (bullets.isEmpty()) {
                appendLine(text.take(650))
            } else {
                bullets.forEach { b ->
                    appendLine("• ${b.take(260)}")
                }
            }
            appendLine()
            append("(Running locally with Brexzen Search Offline Analyzer)")
        }

        return AiReplyResult(content = summary, providerLabel = "Local Offline Analyzer")
    }

    suspend fun ask(
        provider: AiProviderKind,
        model: String,
        apiKey: String?,
        ollamaEndpoint: String,
        prompt: String,
        pageTitle: String,
        pageUrl: String,
        pageText: String,
    ): AiReplyResult = withContext(Dispatchers.IO) {
        if (provider == AiProviderKind.LOCAL_OFFLINE) {
            return@withContext analyzeLocally(prompt, pageTitle, pageUrl, pageText)
        }
        val cleanKey = apiKey?.trim().orEmpty()
        if (provider.requiresKey && cleanKey.isEmpty()) {
            return@withContext AiReplyResult(
                content = "No API key is saved for ${provider.label}. Add one in Manage > Settings & AI Vault.",
                providerLabel = provider.label,
                isError = true,
            )
        }

        val contextBlock = buildString {
            appendLine("Active Page Title: $pageTitle")
            appendLine("Active Page URL: $pageUrl")
            if (pageText.isNotBlank()) {
                appendLine("Extracted Page Content (truncated):")
                appendLine(pageText.take(6000))
            }
        }
        val fullPrompt = "$contextBlock\n\nUser Question: $prompt\n\nAnswer concisely and accurately."

        val normalizedModel = model.trim()
            .ifBlank { provider.defaultModel }
            .removePrefix("models/")

        runCatching {
            when (provider) {
                AiProviderKind.GEMINI -> callGemini(cleanKey, normalizedModel, fullPrompt)
                AiProviderKind.OPENAI -> callOpenAiCompatible(
                    endpoint = "https://api.openai.com/v1/chat/completions",
                    apiKey = cleanKey,
                    model = normalizedModel,
                    prompt = fullPrompt,
                    providerLabel = "Google/OpenAI ($normalizedModel)",
                )
                AiProviderKind.OPENROUTER -> callOpenAiCompatible(
                    endpoint = "https://openrouter.ai/api/v1/chat/completions",
                    apiKey = cleanKey,
                    model = normalizedModel,
                    prompt = fullPrompt,
                    providerLabel = "OpenRouter ($normalizedModel)",
                )
                AiProviderKind.ANTHROPIC -> callAnthropic(cleanKey, normalizedModel, fullPrompt)
                AiProviderKind.OLLAMA -> callOllama(ollamaEndpoint, normalizedModel, fullPrompt)
                AiProviderKind.LOCAL_OFFLINE -> analyzeLocally(prompt, pageTitle, pageUrl, pageText)
            }
        }.getOrElse { err ->
            AiReplyResult(
                content = "AI request failed (${provider.label}): ${err.message ?: "Network error"}",
                providerLabel = provider.label,
                isError = true,
            )
        }
    }

    private fun postJson(
        endpoint: String,
        headers: Map<String, String>,
        body: JSONObject,
    ): JSONObject {
        val conn = (URL(endpoint).openConnection() as HttpURLConnection).apply {
            requestMethod = "POST"
            doOutput = true
            connectTimeout = 8000
            readTimeout = 28000
            setRequestProperty("Content-Type", "application/json")
            headers.forEach { (k, v) -> setRequestProperty(k, v) }
        }
        conn.outputStream.use { os ->
            os.write(body.toString().toByteArray(Charsets.UTF_8))
        }
        val code = conn.responseCode
        val stream = if (code in 200..299) conn.inputStream else conn.errorStream
        val text = stream?.bufferedReader()?.use { it.readText() }.orEmpty()
        if (code !in 200..299) {
            throw IllegalStateException("HTTP $code: ${text.take(260)}")
        }
        return JSONObject(text)
    }

    private fun callGemini(apiKey: String, model: String, prompt: String): AiReplyResult {
        val url = "https://generativelanguage.googleapis.com/v1beta/models/$model:generateContent?key=$apiKey"
        val body = JSONObject().apply {
            put(
                "contents",
                JSONArray().put(
                    JSONObject().put(
                        "parts",
                        JSONArray().put(JSONObject().put("text", prompt))
                    )
                )
            )
        }
        val json = postJson(url, emptyMap(), body)
        val reply = json.optJSONArray("candidates")
            ?.optJSONObject(0)
            ?.optJSONObject("content")
            ?.optJSONArray("parts")
            ?.optJSONObject(0)
            ?.optString("text")
            ?.trim()
            .orEmpty()
        if (reply.isEmpty()) throw IllegalStateException("Empty Gemini response")
        return AiReplyResult(reply, "Google Gemini ($model)")
    }

    private fun callOpenAiCompatible(
        endpoint: String,
        apiKey: String,
        model: String,
        prompt: String,
        providerLabel: String,
    ): AiReplyResult {
        val body = JSONObject().apply {
            put("model", model)
            put(
                "messages",
                JSONArray().put(
                    JSONObject().apply {
                        put("role", "user")
                        put("content", prompt)
                    }
                )
            )
        }
        val json = postJson(endpoint, mapOf("Authorization" to "Bearer $apiKey"), body)
        val reply = json.optJSONArray("choices")
            ?.optJSONObject(0)
            ?.optJSONObject("message")
            ?.optString("content")
            ?.trim()
            .orEmpty()
        if (reply.isEmpty()) throw IllegalStateException("Empty response")
        return AiReplyResult(reply, providerLabel)
    }

    private fun callAnthropic(apiKey: String, model: String, prompt: String): AiReplyResult {
        val body = JSONObject().apply {
            put("model", model)
            put("max_tokens", 1024)
            put(
                "messages",
                JSONArray().put(
                    JSONObject().apply {
                        put("role", "user")
                        put("content", prompt)
                    }
                )
            )
        }
        val json = postJson(
            "https://api.anthropic.com/v1/messages",
            mapOf("x-api-key" to apiKey, "anthropic-version" to "2023-06-01"),
            body,
        )
        val reply = json.optJSONArray("content")
            ?.optJSONObject(0)
            ?.optString("text")
            ?.trim()
            .orEmpty()
        if (reply.isEmpty()) throw IllegalStateException("Empty Claude response")
        return AiReplyResult(reply, "Anthropic Claude ($model)")
    }

    private fun callOllama(endpointBase: String, model: String, prompt: String): AiReplyResult {
        val base = endpointBase.trimEnd('/')
        val body = JSONObject().apply {
            put("model", model)
            put("prompt", prompt)
            put("stream", false)
        }
        val json = postJson("$base/api/generate", emptyMap(), body)
        val reply = json.optString("response").trim()
        if (reply.isEmpty()) throw IllegalStateException("Empty Ollama response")
        return AiReplyResult(reply, "Ollama ($model)")
    }
}
