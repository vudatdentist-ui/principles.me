import { instrumentAiProvider } from "@/lib/observability/ai-provider";
import type { AiProvider } from "./ai-provider";
import { OpenAIResponsesProvider } from "./openai-responses-provider";

type ProviderOptions = {
  maxTokens?: number;
  timeoutMs?: number;
};

export function aiProviderConfigured(): boolean {
  return new OpenAIResponsesProvider().isConfigured();
}

export function createAiProvider(options: ProviderOptions = {}): AiProvider {
  return instrumentAiProvider(new OpenAIResponsesProvider(options));
}
