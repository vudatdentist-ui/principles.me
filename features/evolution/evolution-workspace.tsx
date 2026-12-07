"use client";

import { T, useI18n } from "@/features/i18n/locale";
import { AutoTextarea } from "@/features/ui/auto-textarea";
import { ChapterNav } from "@/features/ui/chapter-nav";

import { jsonRequest } from "@/features/ui/json-request";

import { useRef, useState } from "react";
import type {
  GoalDiscoveryResult,
  GoalDraft,
  ProblemProposal,
} from "@/features/people/contracts";
import type {
  DiagnosisProposal,
  DesignProposal,
  OutcomeComparison,
} from "@/features/people/execution-contracts";
import type { EvolutionStage, EvolutionState } from "./contracts";
import { EvolutionMemory } from "./evolution-memory";
import { EvolutionStepExplorer } from "./evolution-step-explorer";
import { ExecutionActionList } from "./execution-action-list";
import styles from "./evolution-workspace.module.css";

const emptyGoal: GoalDraft = {
  acceptedTradeoffs: "",
  desiredState: "",
  measures: "",
  nonNegotiables: "",
  successConditions: "",
  whyItMatters: "",
};

const firstGoalQuestion: GoalDiscoveryResult = {
  field: "desiredState",
  kind: "question",
  question: "What do you really want?",
};

const stageNarrative: Record<EvolutionStage, { label: string }> = {
  dream: { label: "Dream" }, reality: { label: "Reality" },
  problem: { label: "Gap" }, diagnosis: { label: "Diagnosis" },
  design: { label: "Design" }, do: { label: "Do" },
  outcome: { label: "Outcome" }, reflection: { label: "Reflection" },
  principle: { label: "Principle" },
};

function sentence(value: string | null | undefined, fallback = "—") {
  return value?.trim() || fallback;
}

async function fetchEvolution(query = ""): Promise<EvolutionState> {
  const response = await fetch(`/api/evolution/state${query}`, {
    cache: "no-store",
  });
  if (!response.ok) throw new Error("Could not refresh Me.");
  return response.json() as Promise<EvolutionState>;
}

export function EvolutionWorkspace({
  initialState,
}: {
  initialState: EvolutionState;
}) {
  const { t } = useI18n();
  const [state, setState] = useState(initialState);
  const operationPending = useRef(false);
  const [working, setWorking] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [insufficientReflectionId, setInsufficientReflectionId] = useState<string | null>(null);

  const [goalDraft, setGoalDraft] = useState<GoalDraft>(emptyGoal);
  const [goalDiscovery, setGoalDiscovery] =
    useState<GoalDiscoveryResult>(firstGoalQuestion);
  const [realityText, setRealityText] = useState("");
  const [problemProposal, setProblemProposal] =
    useState<ProblemProposal | null>(null);
  const [problemStatement, setProblemStatement] = useState("");
  const [problemGap, setProblemGap] = useState("");
  const [diagnosisDraft, setDiagnosisDraft] =
    useState<DiagnosisProposal | null>(null);
  const [designDraft, setDesignDraft] = useState<DesignProposal | null>(null);
  const [outcomeText, setOutcomeText] = useState("");
  const [comparison, setComparison] = useState<OutcomeComparison | null>(null);
  const [surprise, setSurprise] = useState("");
  const [learning, setLearning] = useState("");
  const [principleRule, setPrincipleRule] = useState<string | null>(null);
  const [principleTrigger, setPrincipleTrigger] = useState<string | null>(null);
  const [principleRationale, setPrincipleRationale] = useState<string | null>(null);
  const narrative = stageNarrative[state.stage];

  function resetTransient() {
    setProblemProposal(null);
    setProblemStatement("");
    setProblemGap("");
    setDiagnosisDraft(null);
    setDesignDraft(null);
    setOutcomeText("");
    setComparison(null);
    setSurprise("");
    setLearning("");
    setPrincipleRule(null);
    setPrincipleTrigger(null);
    setPrincipleRationale(null);
    setRealityText("");
  }

  async function refresh() {
    const query = state.selectedGoalId
      ? `?goalId=${encodeURIComponent(state.selectedGoalId)}`
      : "";
    setState(await fetchEvolution(query));
  }

  async function run(label: string, action: () => Promise<void>) {
    if (operationPending.current) return;
    operationPending.current = true;
    setWorking(label);
    setError(null);
    try {
      await action();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t("Request failed."));
    } finally {
      operationPending.current = false;
      setWorking(null);
    }
  }

  async function selectGoal(goalId: string) {
    if (goalId === state.selectedGoalId) return;
    await run("switch", async () => {
      const next = await fetchEvolution(`?goalId=${encodeURIComponent(goalId)}`);
      resetTransient();
      setGoalDraft(emptyGoal);
      setGoalDiscovery(firstGoalQuestion);
      setState(next);
    });
  }

  async function startNewGoal() {
    if (!state.dream) return;
    await run("switch", async () => {
      const next = await fetchEvolution("?new=1");
      resetTransient();
      setGoalDraft(emptyGoal);
      setGoalDiscovery(firstGoalQuestion);
      setState(next);
    });
  }

  async function continueGoalDiscovery() {
    await run("dream", async () => {
      setGoalDiscovery(
        await jsonRequest<GoalDiscoveryResult>("/api/people/goal-discovery", {
          body: JSON.stringify(goalDraft),
          method: "POST",
        }),
      );
    });
  }

  async function commitGoal() {
    await run("dream", async () => {
      await jsonRequest("/api/people/goals", {
        body: JSON.stringify(goalDraft),
        method: "POST",
      });
      setGoalDraft(emptyGoal);
      setGoalDiscovery(firstGoalQuestion);
      setState(await fetchEvolution());
    });
  }

  async function recordReality() {
    if (!state.dream) return;
    await run("reality", async () => {
      await jsonRequest("/api/people/reality", {
        body: JSON.stringify({
          goalId: state.dream?.id,
          statement: realityText,
        }),
        method: "POST",
      });
      setRealityText("");
      await refresh();
    });
  }

  async function proposeProblem() {
    if (!state.dream || !state.reality) return;
    await run("problem", async () => {
      const proposal = await jsonRequest<ProblemProposal>(
        "/api/people/problems/propose",
        {
          body: JSON.stringify({
            goalId: state.dream?.id,
            observationId: state.reality?.observationId,
          }),
          method: "POST",
        },
      );
      setProblemProposal(proposal);
      setProblemGap(proposal.gap);
      setProblemStatement(proposal.statement);
    });
  }

  async function confirmProblem() {
    if (!state.dream || !state.reality) return;
    await run("problem", async () => {
      await jsonRequest("/api/people/problems", {
        body: JSON.stringify({
          gap: problemGap,
          goalId: state.dream?.id,
          observationId: state.reality?.observationId,
          statement: problemStatement,
          suggestionId: problemProposal?.suggestionId ?? null,
        }),
        method: "POST",
      });
      setProblemProposal(null);
      setProblemGap("");
      setProblemStatement("");
      await refresh();
    });
  }

  async function proposeDiagnosis() {
    if (!state.problem) return;
    await run("diagnosis", async () => {
      setDiagnosisDraft(
        await jsonRequest<DiagnosisProposal>("/api/people/diagnoses/propose", {
          body: JSON.stringify({ problemId: state.problem?.id }),
          method: "POST",
        }),
      );
    });
  }

  async function confirmDiagnosis() {
    if (!state.problem || !diagnosisDraft) return;
    await run("diagnosis", async () => {
      await jsonRequest("/api/people/diagnoses", {
        body: JSON.stringify({
          ...diagnosisDraft,
          problemId: state.problem?.id,
        }),
        method: "POST",
      });
      setDiagnosisDraft(null);
      await refresh();
    });
  }

  async function proposeDesign() {
    if (!state.diagnosis) return;
    await run("design", async () => {
      setDesignDraft(
        await jsonRequest<DesignProposal>("/api/people/designs/propose", {
          body: JSON.stringify({ diagnosisId: state.diagnosis?.id }),
          method: "POST",
        }),
      );
    });
  }

  async function confirmDesign() {
    if (!state.diagnosis || !designDraft) return;
    await run("design", async () => {
      await jsonRequest("/api/people/designs", {
        body: JSON.stringify({
          ...designDraft,
          diagnosisId: state.diagnosis?.id,
        }),
        method: "POST",
      });
      setDesignDraft(null);
      await refresh();
    });
  }

  async function updateAction(
    actionId: string,
    status: "completed" | "pending" | "cancelled",
  ) {
    await run("do", async () => {
      await jsonRequest("/api/people/actions", {
        body: JSON.stringify({ actionId, status }),
        method: "POST",
      });
      await refresh();
    });
  }

  async function recordOutcome() {
    if (!state.design || !comparison) return;
    await run("outcome", async () => {
      await jsonRequest("/api/people/outcomes", {
        body: JSON.stringify({
          actualResult: outcomeText,
          comparison,
          designId: state.design?.id,
        }),
        method: "POST",
      });
      setOutcomeText("");
      setComparison(null);
      await refresh();
    });
  }

  async function saveReflection() {
    if (!state.outcome) return;
    await run("reflection", async () => {
      await jsonRequest("/api/people/outcome-reviews", {
        body: JSON.stringify({
          learning,
          outcomeId: state.outcome?.id,
          surprise,
        }),
        method: "POST",
      });
      setSurprise("");
      setLearning("");
      await refresh();
    });
  }

  async function proposePrinciple() {
    const reflection = state.reflection;
    if (!reflection) return;
    await run("principle", async () => {
      setInsufficientReflectionId(null);
      const result = await jsonRequest<{ outcome?: "insufficient_evidence" }>("/api/people/principles/propose", {
        body: JSON.stringify({ reflectionId: reflection.id }),
        method: "POST",
      });
      if (result.outcome === "insufficient_evidence") {
        setInsufficientReflectionId(reflection.id);
        return;
      }
      await refresh();
    });
  }

  async function reviewPrinciple(action: "accept" | "reject" | "revise") {
    if (!state.principle) return;
    await run("principle", async () => {
      await jsonRequest("/api/people/principles/review", {
        body: JSON.stringify({
          action,
          principleId: state.principle?.id,
          ...(action === "revise"
            ? {
                rationale:
                  principleRationale ?? state.principle?.rationale ?? "",
                rule: principleRule ?? state.principle?.rule,
                trigger: principleTrigger ?? state.principle?.trigger,
              }
            : {}),
        }),
        method: "POST",
      });
      setPrincipleRule(null);
      setPrincipleTrigger(null);
      setPrincipleRationale(null);
      await refresh();
    });
  }

  function executionActions() {
    return (
      <ExecutionActionList
        actions={state.actions}
        disabled={working === "do"}
        onStatusChange={(actionId, status) =>
          void updateAction(actionId, status)
        }
      />
    );
  }

  function renderStageAction() {
    if (state.stage === "dream") {
      if (goalDiscovery.kind === "ready") {
        return (
          <div className={styles.actionBody}>
            <div className={styles.goalReview}>
              <strong>{goalDraft.desiredState}</strong>
              <details>
                <summary><T>Details</T></summary>
                <dl>
                  <div>
                    <dt><T>Why</T></dt>
                    <dd>{sentence(goalDraft.whyItMatters)}</dd>
                  </div>
                  <div>
                    <dt><T>Success</T></dt>
                    <dd>{sentence(goalDraft.successConditions)}</dd>
                  </div>
                  <div>
                    <dt><T>Trade-offs</T></dt>
                    <dd>{sentence(goalDraft.acceptedTradeoffs)}</dd>
                  </div>
                  <div>
                    <dt><T>Protect</T></dt>
                    <dd>{sentence(goalDraft.nonNegotiables)}</dd>
                  </div>
                </dl>
              </details>
            </div>
            <button
              className={styles.primary}
              disabled={working === "dream"}
              onClick={() => void commitGoal()}
              type="button"
            >
              {working === "dream" ? t("Saving…") : t("Add goal")}
            </button>
          </div>
        );
      }
      const field = goalDiscovery.field;
      return (
        <div className={styles.actionBody}>
          <label htmlFor="goal-discovery-answer">
            {t(goalDiscovery.question)}
          </label>
          <AutoTextarea
            aria-label={t("Goal discovery answer")}
            id="goal-discovery-answer"
            onChange={(event) =>
              setGoalDraft({ ...goalDraft, [field]: event.target.value })
            }
            rows={4}
            value={goalDraft[field]}
          />
          <button
            className={styles.primary}
            disabled={working === "dream" || goalDraft[field].trim().length < 1}
            id="goal-discovery-continue"
            onClick={() => void continueGoalDiscovery()}
            type="button"
          >
            {working === "dream" ? t("Thinking…") : t("Continue")}
          </button>
        </div>
      );
    }

    if (state.stage === "reality") {
      return (
        <div className={styles.actionBody}>
          <label htmlFor="reality"><T>What is actually true?</T></label>
          <AutoTextarea
            id="reality"
            onChange={(event) => setRealityText(event.target.value)}
            rows={5}
            value={realityText}
          />
          <button
            className={styles.primary}
            disabled={working === "reality" || realityText.trim().length < 3}
            onClick={() => void recordReality()}
            type="button"
          >
            {working === "reality" ? t("Saving…") : t("Record reality")}
          </button>
        </div>
      );
    }

    if (state.stage === "problem") {
      if (!problemProposal) {
        return (
          <div className={styles.actionBody}>
            <button
              className={styles.primary}
              disabled={working === "problem"}
              onClick={() => void proposeProblem()}
              type="button"
            >
              {working === "problem" ? t("Looking…") : t("Find the problem")}
            </button>
          </div>
        );
      }
      return (
        <div className={styles.actionBody}>
          <Field label="Gap" onChange={setProblemGap} value={problemGap} />
          <Field
            label="Problem"
            onChange={setProblemStatement}
            value={problemStatement}
          />
          <button
            className={styles.primary}
            disabled={
              working === "problem" || problemStatement.trim().length < 3
            }
            onClick={() => void confirmProblem()}
            type="button"
          >
            {working === "problem" ? t("Saving…") : t("Name this problem")}
          </button>
        </div>
      );
    }

    if (state.stage === "diagnosis") {
      if (!diagnosisDraft) {
        return (
          <div className={styles.actionBody}>
            <button
              className={styles.primary}
              disabled={working === "diagnosis"}
              onClick={() => void proposeDiagnosis()}
              type="button"
            >
              {working === "diagnosis"
                ? t("Diagnosing…")
                : t("Diagnose the root cause")}
            </button>
          </div>
        );
      }
      return (
        <div className={styles.actionBody}>
          <Field
            label="Symptom"
            onChange={(value) =>
              setDiagnosisDraft({ ...diagnosisDraft, symptom: value })
            }
            value={diagnosisDraft.symptom}
          />
          <Field
            label="Proximate cause"
            onChange={(value) =>
              setDiagnosisDraft({ ...diagnosisDraft, proximateCause: value })
            }
            value={diagnosisDraft.proximateCause}
          />
          <Field
            label="Root-cause hypothesis"
            onChange={(value) =>
              setDiagnosisDraft({
                ...diagnosisDraft,
                rootCauseHypothesis: value,
              })
            }
            value={diagnosisDraft.rootCauseHypothesis}
          />
          <details className={styles.disclosure}>
            <summary><T>Evidence</T></summary>
            <Field
              label="For"
              onChange={(value) =>
                setDiagnosisDraft({
                  ...diagnosisDraft,
                  supportingEvidence: value,
                })
              }
              value={diagnosisDraft.supportingEvidence}
            />
            <Field
              label="Against"
              onChange={(value) =>
                setDiagnosisDraft({
                  ...diagnosisDraft,
                  contradictingEvidence: value,
                })
              }
              value={diagnosisDraft.contradictingEvidence}
            />
            <Field
              label="Alternatives"
              onChange={(value) =>
                setDiagnosisDraft({
                  ...diagnosisDraft,
                  alternativeHypotheses: value,
                })
              }
              value={diagnosisDraft.alternativeHypotheses}
            />
            <Field
              label="Uncertainty"
              onChange={(value) =>
                setDiagnosisDraft({ ...diagnosisDraft, uncertainty: value })
              }
              value={diagnosisDraft.uncertainty}
            />
          </details>
          <button
            className={styles.primary}
            disabled={
              working === "diagnosis" ||
              diagnosisDraft.rootCauseHypothesis.trim().length < 3
            }
            onClick={() => void confirmDiagnosis()}
            type="button"
          >
            {working === "diagnosis" ? t("Saving…") : t("Accept this diagnosis")}
          </button>
        </div>
      );
    }

    if (state.stage === "design") {
      if (!designDraft) {
        return (
          <div className={styles.actionBody}>
            <button
              className={styles.primary}
              disabled={working === "design"}
              onClick={() => void proposeDesign()}
              type="button"
            >
              {working === "design" ? t("Designing…") : t("Design the machine")}
            </button>
          </div>
        );
      }
      return (
        <div className={styles.actionBody}>
          <Field
            label="Machine change"
            onChange={(value) =>
              setDesignDraft({ ...designDraft, machineChange: value })
            }
            value={designDraft.machineChange}
          />
          <Field
            label="Expected result"
            onChange={(value) =>
              setDesignDraft({ ...designDraft, expectedResult: value })
            }
            value={designDraft.expectedResult}
          />
          <Field
            label="Success signal"
            onChange={(value) =>
              setDesignDraft({ ...designDraft, successSignal: value })
            }
            value={designDraft.successSignal}
          />
          <details className={styles.disclosure}>
            <summary><T>Why</T></summary>
            <Field
              label="Rationale"
              onChange={(value) =>
                setDesignDraft({ ...designDraft, rationale: value })
              }
              value={designDraft.rationale}
            />
          </details>
          <div className={styles.actionDrafts}>
            {designDraft.actions.map((action, index) => (
              <input
                aria-label={t("Action {count}", { count: index + 1 })}
                key={index}
                onChange={(event) => {
                  const actions = [...designDraft.actions];
                  actions[index] = event.target.value;
                  setDesignDraft({ ...designDraft, actions });
                }}
                value={action}
              />
            ))}
          </div>
          <button
            className={styles.primary}
            disabled={
              working === "design" ||
              designDraft.machineChange.trim().length < 3
            }
            onClick={() => void confirmDesign()}
            type="button"
          >
            {working === "design" ? t("Saving…") : t("Adopt this design")}
          </button>
        </div>
      );
    }

    if (state.stage === "do") {
      return (
        <div className={styles.actionBody}>
          <strong className={styles.machineChange}>
            {state.design?.machineChange}
          </strong>
          {executionActions()}
          <p className={styles.outcomeNote}><T>Completing actions is not an outcome. Record what actually changed.</T></p>
        </div>
      );
    }

    if (state.stage === "outcome") {
      return (
        <div className={styles.actionBody}>
          <details className={styles.disclosure}>
            <summary><T>Execution</T></summary>
            {executionActions()}
          </details>
          <div className={styles.expectedActual}>
            <div>
              <span><T>Expected</T></span>
              <strong>{state.design?.expectedResult}</strong>
            </div>
            <div>
              <span><T>Actual</T></span>
              <AutoTextarea
                aria-label={t("Actual outcome")}
                onChange={(event) => setOutcomeText(event.target.value)}
                rows={4}
                value={outcomeText}
              />
            </div>
          </div>
          <div
            className={styles.choiceRow}
            aria-label={t("Outcome comparison")}
            role="group"
          >
            {(
              ["improved", "mixed", "worse", "unclear"] as OutcomeComparison[]
            ).map((value) => (
              <button
                aria-pressed={comparison === value}
                key={value}
                onClick={() => setComparison(value)}
                type="button"
              >
                {t(value)}
              </button>
            ))}
          </div>
          <button
            className={styles.primary}
            disabled={
              working === "outcome" ||
              outcomeText.trim().length < 3 ||
              !comparison
            }
            onClick={() => void recordOutcome()}
            type="button"
          >
            {working === "outcome" ? t("Saving…") : t("Record outcome")}
          </button>
        </div>
      );
    }

    if (state.stage === "reflection") {
      return (
        <div className={styles.actionBody}>
          {state.outcome ? (
            <div className={styles.reflectionContext}>
              <span><T>Actual outcome</T></span>
              <p>{state.outcome.actualResult}</p>
            </div>
          ) : null}
          <Field
            label="What hurt or surprised you?"
            onChange={setSurprise}
            value={surprise}
          />
          <Field
            label="What did this teach you?"
            onChange={setLearning}
            value={learning}
          />
          <button
            className={styles.primary}
            disabled={working === "reflection" || learning.trim().length < 3}
            onClick={() => void saveReflection()}
            type="button"
          >
            {working === "reflection" ? t("Saving…") : t("Save reflection")}
          </button>
        </div>
      );
    }

    const principle = state.principle;
    if (!principle || principle.acceptanceState === "rejected") {
      return (
        <div className={styles.actionBody}>
          <button
            className={styles.primary}
            disabled={working === "principle"}
            onClick={() => void proposePrinciple()}
            type="button"
          >
            {working === "principle" ? t("Distilling…") : t("Distill a principle")}
          </button>
          {state.reflection && insufficientReflectionId === state.reflection.id ? (
            <p role="status"><T>This reflection needs more evidence before it can support a principle.</T></p>
          ) : null}
          <a className={styles.textLink} href="/learning">
            <T>Principles library →</T>
          </a>
        </div>
      );
    }

    if (principle.acceptanceState === "pending") {
      return (
        <div className={styles.actionBody}>
          <div className={styles.principleCandidate}>
            <p><T>When</T> {principle.trigger}</p>
            <h3>{principle.rule}</h3>
          </div>
          <details className={styles.disclosure}>
            <summary><T>Edit</T></summary>
            <Field
              label="When"
              onChange={setPrincipleTrigger}
              value={principleTrigger ?? principle.trigger}
            />
            <Field
              label="Then"
              onChange={setPrincipleRule}
              value={principleRule ?? principle.rule}
            />
            <Field
              label="Why"
              onChange={setPrincipleRationale}
              value={principleRationale ?? principle.rationale ?? ""}
            />
            <button
              className={styles.secondary}
              disabled={working === "principle"}
              onClick={() => void reviewPrinciple("revise")}
              type="button"
            >
              <T>Revise and test</T>
            </button>
          </details>
          <div className={styles.buttonRow}>
            <button
              className={styles.primary}
              disabled={working === "principle"}
              onClick={() => void reviewPrinciple("accept")}
              type="button"
            >
              <T>Accept for testing</T>
            </button>
            <button
              className={styles.secondary}
              disabled={working === "principle"}
              onClick={() => void reviewPrinciple("reject")}
              type="button"
            >
              <T>Reject</T>
            </button>
          </div>
        </div>
      );
    }

    return (
      <div className={styles.actionBody}>
        <div className={styles.livePrinciple}>
          <span>{t(principle.lifecycleState)}</span>
          <h3>{principle.rule}</h3>
          <p><T>When</T> {principle.trigger}</p>
        </div>
        <label htmlFor="principle-reality"><T>What is true now?</T></label>
        <AutoTextarea
          id="principle-reality"
          onChange={(event) => setRealityText(event.target.value)}
          rows={4}
          value={realityText}
        />
        <button
          className={styles.primary}
          disabled={working === "reality" || realityText.trim().length < 3}
          onClick={() => void recordReality()}
          type="button"
        >
          <T>Record reality</T>
        </button>
        <a className={styles.textLink} href="/learning">
          <T>Principles library →</T>
        </a>
      </div>
    );
  }

  return (
    <div aria-busy={working !== null} className={styles.workspace}>
      <section className={styles.hero} aria-labelledby="me-title">
        <div className={styles.heroCopy}>
          {state.dream ? <p className={styles.eyebrow}><T>Me</T> / <T>Goal</T></p> : null}
          <h1 id="me-title">{state.dream?.desiredState || t("Me")}</h1>
        </div>
        <aside className={styles.heroMeta} aria-label={t("Current chapter")}>
          <span><T>Current step</T></span>
          <strong>{t(narrative.label)}</strong>
          <button
            className={styles.addGoal}
            disabled={working !== null}
            onClick={() => void startNewGoal()}
            type="button"
          >
            + {t("Goal")}
          </button>
        </aside>
      </section>

      {error ? (
        <div className={styles.error} role="alert">
          {t(error)}
        </div>
      ) : null}

      {state.goals.length > 0 ? (
        <section className={styles.goalPortfolio} aria-label={t("My goals")}>
          {state.goals.map((goal) => (
            <button
              aria-pressed={state.selectedGoalId === goal.id}
              className={styles.goalCard}
              disabled={working !== null}
              key={goal.id}
              onClick={() => void selectGoal(goal.id)}
              type="button"
            >
              <strong>{goal.desiredState}</strong>
              <span>{t(goal.nextAction.label)}</span>
              {goal.attentionCount > 0 ? <b>{goal.attentionCount}</b> : null}
            </button>
          ))}
        </section>
      ) : null}

      {state.dream ? (
        <ChapterNav label={t("Goal chapters")} chapters={[
          { number: "01", href: "#current-action", label: t("Current action") },
          { number: "02", href: "#five-steps", label: t("5 Steps") },
          ...(state.diagnosis || state.design || state.outcome || state.reflection || state.principle
            ? [{ number: "03", href: "#cycle-history" as const, label: t("Story so far") }]
            : []),
        ]} />
      ) : null}

      {!state.dream ? (
        <section className={styles.next} aria-label={t("Current action")} aria-labelledby="new-goal-title" data-empty="true">
          <p className={styles.eyebrow}>
            {t(narrative.label)}
          </p>
          <h2 id="new-goal-title"><T>Clarify a goal</T></h2>
          
          <div className={styles.sceneWork}>
            
            {renderStageAction()}
          </div>
        </section>
      ) : (
        <>
          <section className={styles.next} id="current-action" aria-label={t("Current action")}>
            <p className={styles.eyebrow} aria-hidden="true">01</p>
            <h2 id="next-action-title">{t(state.nextAction.label)}</h2>
            

            <section
              className={styles.sceneContext}
              aria-label={t("Dream and reality")}
            >
              <article className={styles.contextItem}>
                <span><T>Dream</T></span>
                <h3>{state.dream.desiredState}</h3>
              </article>
              <article className={styles.contextItem}>
                <span><T>Reality</T></span>
                <strong>
                  {state.reality?.statement || t("Not observed yet")}
                </strong>
              </article>
              <article
                className={`${styles.contextItem} ${styles.contextGap}`}
                aria-label={t("Active gap")}
              >
                <span><T>Gap</T></span>
                <strong>
                  {state.problem
                    ? sentence(state.problem.gap, state.problem.statement)
                    : t("Not named yet")}
                </strong>
              </article>
            </section>

            {state.attention.length > 0 ? (
              <aside className={styles.attention} aria-label={t("Needs attention")}>
                <span><T>Attention</T></span>
                {state.attention.slice(0, 2).map((item) => (
                  <strong key={item.kind}>{t(item.title)}</strong>
                ))}
              </aside>
            ) : null}

            <div className={styles.sceneWork}>
              {renderStageAction()}
            </div>
          </section>

          <section
            className={styles.fiveSteps}
            id="five-steps"
            aria-labelledby="five-steps-title"
          >
            <div className={styles.sectionLead}>
              <div>
                
                <h2 id="five-steps-title"><T>5 Steps</T></h2>
              </div>
              
            </div>
            <EvolutionStepExplorer state={state} />
          </section>

          <EvolutionMemory state={state} />
        </>
      )}
    </div>
  );
}

function Field({
  label,
  onChange,
  value,
}: {
  label: string;
  onChange: (value: string) => void;
  value: string;
}) {
  const { t } = useI18n();
  return (
    <label className={styles.field}>
      <span>{t(label)}</span>
      <AutoTextarea
        aria-label={t(label)}
        onChange={(event) => onChange(event.target.value)}
        rows={3}
        value={value}
      />
    </label>
  );
}

