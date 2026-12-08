import { instrumentAiProvider } from "@/lib/observability/ai-provider";
import { errorFields, logEvent } from "@/lib/observability/logger";
import type { AiProvider } from "./ai-provider";
import { DeepSeekProvider } from "./deepseek-provider";
import { OpenAIResponsesProvider } from "./openai-responses-provider";
import { AiProviderError } from "./provider-error";
import type {
  GenerateObjectRequest,
  GenerateTextRequest,
  StreamTextRequest,
} from "./types";

type ProviderOptions = {
  maxTokens?: number;
  timeoutMs?: number;
};

function stopsFallback(error: unknown): boolean {
  return error instanceof AiProviderError &&
    (error.code === "aborted" || error.code === "usage_limit");
}

class FallbackAiProvider implements AiProvider {
  readonly id = "litellm-with-deepseek-fallback";

  constructor(
    private readonly primary: AiProvider,
    private readonly fallback: AiProvider,
  ) {}

  private reportFallback(operation: string, error: unknown): void {
    logEvent("warn", "ai.fallback.used", {
      ...errorFields(error),
      fallbackProvider: this.fallback.id,
      operation,
      primaryProvider: this.primary.id,
    });
  }

  async generateObject<T>(request: GenerateObjectRequest<T>): Promise<T> {
    try {
      return await this.primary.generateObject(request);
    } catch (error) {
      if (stopsFallback(error)) {
        throw error;
      }
      this.reportFallback("generateObject", error);
      try {
        return await this.fallback.generateObject(request);
      } catch (fallbackError) {
        // Preserve the schema failure so callers can retry with a simpler prompt
        // when the fallback provider is unavailable.
        if (
          error instanceof AiProviderError &&
          error.code === "invalid_model_output" &&
          fallbackError instanceof AiProviderError &&
          fallbackError.code !== "aborted"
        ) {
          throw error;
        }
        throw fallbackError;
      }
    }
  }

  async generateText(request: GenerateTextRequest): Promise<string> {
    try {
      return await this.primary.generateText(request);
    } catch (error) {
      if (stopsFallback(error)) {
        throw error;
      }
      this.reportFallback("generateText", error);
      return this.fallback.generateText(request);
    }
  }

  async *streamText(request: StreamTextRequest): AsyncIterable<string> {
    let emitted = false;
    try {
      for await (const token of this.primary.streamText(request)) {
        emitted = true;
        yield token;
      }
      return;
    } catch (error) {
      if (emitted || stopsFallback(error)) {
        throw error;
      }
      this.reportFallback("streamText", error);
    }

    yield* this.fallback.streamText(request);
  }
}

export function aiProviderConfigured(): boolean {
  return Boolean(
    process.env.LITELLM_API_KEY?.trim() || process.env.DEEPSEEK_API_KEY?.trim(),
  );
}

export function createAiProvider(options: ProviderOptions = {}): AiProvider {
  const primaryRaw = new OpenAIResponsesProvider(options);
  const fallbackRaw = new DeepSeekProvider(options);
  const primaryConfigured = primaryRaw.isConfigured();
  const fallbackConfigured = Boolean(process.env.DEEPSEEK_API_KEY?.trim());
  const primary = instrumentAiProvider(primaryRaw);
  const fallback = instrumentAiProvider(fallbackRaw);

  if (primaryConfigured && fallbackConfigured) {
    return new FallbackAiProvider(primary, fallback);
  }
  if (primaryConfigured) {
    return primary;
  }
  return fallback;
}
