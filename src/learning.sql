with cases as (
 select r.id,r.created_at,jsonb_build_object(
   'reflectionId',r.id,'goal',g.desired_state,'problem',p.statement,
   'diagnosis',d.root_cause_hypothesis,'design',s.machine_change,
   'phase',case when o.id is null then 'reflection' else 'outcome_review' end,
   'expected',r.expected,'happened',r.happened,'learning',r.learning,'surprise',r.surprise,
   'recurring',r.recurring,'recurrenceNote',r.recurrence_note,
   'outcome',case when o.id is not null then jsonb_build_object(
     'actualResult',o.actual_result,'expectedResult',o.expected_result,'comparison',o.comparison) end) as item
 from reflections r join goals g on g.workspace_id=r.workspace_id and g.id=r.goal_id
 join problems p on p.workspace_id=r.workspace_id and p.id=r.problem_id
 left join outcome_reflections link on link.workspace_id=r.workspace_id and link.reflection_id=r.id
 left join outcomes o on o.workspace_id=r.workspace_id and o.id=link.outcome_id
 left join diagnoses d on d.workspace_id=r.workspace_id and d.id=o.diagnosis_id
 left join designs s on s.workspace_id=r.workspace_id and s.id=o.design_id
 where r.workspace_id=$1 and r.status='completed'
)
select jsonb_build_object('historyCount',(select count(*) from cases),
 'patterns',array(select jsonb_build_object('id',p.id,'kind',p.kind,'statement',p.statement,
  'implication',p.implication,'confidence',p.confidence,'uncertainty',p.uncertainty,
  'supportingEvidence',p.supporting_evidence,'contradictingEvidence',p.contradicting_evidence,
  'lifecycleState',p.lifecycle_state,'acceptanceState',p.acceptance_state,'appliedAt',p.applied_at,
  'principleRevisionProposal',a.payload->'principleRevision',
  'appliedRevision',case when v.id is not null then jsonb_build_object(
    'principleId',v.principle_id,'previousTrigger',v.previous_trigger,'previousRule',v.previous_rule,
    'previousRationale',v.previous_rationale,'revisedTrigger',v.revised_trigger,
    'revisedRule',v.revised_rule,'revisedRationale',v.revised_rationale) end,
  'cases',array(select c.item from learning_pattern_cases pc join cases c on c.id=pc.reflection_id
                where pc.workspace_id=p.workspace_id and pc.pattern_id=p.id order by pc.position))
 from learning_patterns p left join ai_suggestions a on a.workspace_id=p.workspace_id and a.id=p.origin_ai_suggestion_id
 left join principle_learning_revisions v on v.workspace_id=p.workspace_id and v.pattern_id=p.id
 where p.workspace_id=$1 order by p.created_at desc,p.id)),
 array(select item from cases order by created_at desc,id limit 2)
