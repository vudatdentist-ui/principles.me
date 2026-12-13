select jsonb_build_object(
 'goals',array(select jsonb_build_object('id',id,'status',status,'desiredState',desired_state,
   'acceptedTradeoffs',coalesce(accepted_tradeoffs,''),'measures',coalesce(measures,''),
   'nonNegotiables',coalesce(non_negotiables,''),'successConditions',coalesce(success_conditions,''),
   'whyItMatters',coalesce(why_it_matters,'')) from goals where workspace_id=$1 and ($2::uuid is null or id=$2) order by created_at desc,id),
 'reality',array(select jsonb_build_object('observationId',o.id,'goalId',o.goal_id,'statement',o.statement,
   'observedAt',coalesce(e.observed_at,o.created_at)) from observations o
   left join observation_evidence link on link.workspace_id=o.workspace_id and link.observation_id=o.id
   left join evidence_records e on e.workspace_id=o.workspace_id and e.id=link.evidence_id
   where o.workspace_id=$1 and ($2::uuid is null or o.id=$2) and o.acceptance_state in ('accepted','revised') order by o.created_at desc,o.id),
 'problems',array(select jsonb_build_object('id',id,'goalId',goal_id,'statement',statement,'gap',gap,'status',status)
   from problems where workspace_id=$1 and ($2::uuid is null or id=$2) order by created_at desc,id),
 'reflections',array(select jsonb_build_object('id',id,'goalId',goal_id,'problemId',problem_id,'expected',expected,
   'happened',happened,'learning',learning,'surprise',surprise,'recurring',recurring,'recurrenceNote',recurrence_note,
   'status',status) from reflections where workspace_id=$1 and ($2::uuid is null or id=$2) order by created_at desc,id),
 'principles',array(select jsonb_build_object('id',id,'trigger',trigger,'rule',rule,'rationale',rationale,
   'originReflectionId',origin_reflection_id,'confidence',confidence,'acceptanceState',acceptance_state,
   'lifecycleState',lifecycle_state) from principles where workspace_id=$1 and ($2::uuid is null or id=$2) order by created_at desc,id)
),jsonb_build_object(
 'diagnoses',array(select jsonb_build_object('id',id,'problemId',problem_id,'goalId',goal_id,'symptom',symptom,
   'acceptanceState',acceptance_state,'alternativeHypotheses',alternative_hypotheses,'confidence',confidence,
   'contradictingEvidence',contradicting_evidence,'proximateCause',proximate_cause,
   'rootCauseHypothesis',root_cause_hypothesis,'supportingEvidence',supporting_evidence,'uncertainty',uncertainty)
   from diagnoses where workspace_id=$1 and ($2::uuid is null or id=$2) order by created_at desc,id),
 'designs',array(select jsonb_build_object('id',id,'goalId',goal_id,'problemId',problem_id,'diagnosisId',diagnosis_id,
   'rationale',rationale,'expectedResult',expected_result,'machineChange',machine_change,'successSignal',success_signal,
   'acceptanceState',acceptance_state,'lifecycleState',lifecycle_state)
   from designs where workspace_id=$1 and ($2::uuid is null or id=$2) order by created_at desc,id),
 'actions',array(select jsonb_build_object('id',id,'designId',design_id,'commitment',commitment,'position',position,
   'status',status,'completedAt',completed_at) from execution_actions where workspace_id=$1 and ($2::uuid is null or id=$2 or design_id=$2) order by position,id),
 'outcomes',array(select jsonb_build_object('id',id,'goalId',goal_id,'problemId',problem_id,'diagnosisId',diagnosis_id,
   'designId',design_id,'comparison',comparison,'expectedResult',expected_result,'actualResult',actual_result,
   'observedAt',observed_at) from outcomes where workspace_id=$1 and ($2::uuid is null or id=$2) order by created_at desc,id),
 'outcomeReviews',array(select jsonb_build_object('id',r.id,'goalId',r.goal_id,'problemId',r.problem_id,
   'expected',coalesce(r.expected,o.expected_result),'happened',r.happened,'learning',r.learning,'surprise',r.surprise,
   'outcomeId',o.id) from reflections r join outcome_reflections link on link.workspace_id=r.workspace_id and link.reflection_id=r.id
   join outcomes o on o.workspace_id=r.workspace_id and o.id=link.outcome_id
   where r.workspace_id=$1 and ($2::uuid is null or r.id=$2) and r.status='completed' order by r.created_at desc,r.id)
)
