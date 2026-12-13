select json_build_object(
 'handle',p.handle,'name',w.name,'purpose',p.purpose,'membershipRole',me.role,
 'members',array(
   select json_build_object('email',u.email,'membershipRole',m.role)
   from workspace_memberships m join users u on u.id=m.user_id
   where m.workspace_id=w.id and u.status='active' order by m.role desc,u.email),
 'roles',array(
   select json_build_object('id',r.id,'name',r.name,'purpose',r.purpose,'decisionScope',r.decision_scope,
     'memberEmails',array(select u.email from organization_role_assignments a join users u on u.id=a.user_id
       where a.workspace_id=w.id and a.role_id=r.id and u.status='active' order by u.email),
     'responsibilities',array(select json_build_object('id',d.id,'statement',d.statement,'expectedOutcome',d.expected_outcome)
       from organization_responsibilities d where d.workspace_id=w.id and d.role_id=r.id order by d.created_at))
   from organization_roles r where r.workspace_id=w.id order by r.name),
 'teams',array(
   select json_build_object('id',t.id,'name',t.name,'purpose',t.purpose,
     'memberEmails',array(select u.email from organization_team_members a join users u on u.id=a.user_id
       where a.workspace_id=w.id and a.team_id=t.id and u.status='active' order by u.email))
   from organization_teams t where t.workspace_id=w.id order by t.name),
 'issues',array(
   select json_build_object('id',i.id,'title',i.title,'observedReality',i.observed_reality,'tension',i.tension,
     'status',i.status,'createdAt',i.created_at,'createdByEmail',creator.email,
     'resolution',i.resolution,'resolvedByEmail',resolver.email,
     'disagreements',array(
       select json_build_object('id',d.id,'statement',d.statement,'reasoning',d.reasoning,'status',d.status,
         'createdAt',d.created_at,'raisedByEmail',author.email,'resolution',d.resolution,'resolvedByEmail',arbiter.email)
       from organization_disagreements d join users author on author.id=d.raised_by_user_id
       left join users arbiter on arbiter.id=d.resolved_by_user_id
       where d.workspace_id=w.id and d.issue_id=i.id order by d.created_at))
   from organization_issues i join users creator on creator.id=i.created_by_user_id
   left join users resolver on resolver.id=i.resolved_by_user_id
   where i.workspace_id=w.id order by i.created_at desc),
 'contextEvidence',array(
   select json_build_object('id',e.id,'context',e.context,'observation',e.observation,'evidenceFor',e.evidence_for,
     'evidenceAgainst',e.evidence_against,'createdAt',e.created_at,'createdByEmail',author.email,'subjectEmail',subject.email)
   from organization_context_evidence e join users author on author.id=e.created_by_user_id
   join users subject on subject.id=e.subject_user_id where e.workspace_id=w.id order by e.created_at desc))
from workspace_memberships me join workspaces w on w.id=me.workspace_id
join organization_profiles p on p.workspace_id=w.id where me.user_id=$1 order by w.name,w.id
