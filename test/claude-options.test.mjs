import assert from 'node:assert/strict';
import { tmpdir } from 'node:os';
import test from 'node:test';
import { ClaudeDesk } from '../desktop/claude-desk.mjs';

test('Claude Code démarre en mode Éco avec un budget et sans sous-agents',async()=>{
  let request;
  let finish;
  const closed=new Promise(resolve=>{finish=resolve;});
  const monitor={connect:async()=>({state:'listening'}),plugin:tmpdir()};
  const desk=new ClaudeDesk(monitor,()=>{}, {
    executable:async()=>'/claude-test',
    openQuery:({options})=>{
      request=options;
      return {close:finish,async *[Symbol.asyncIterator](){await closed;}};
    },
  });
  await desk.choose(tmpdir());
  await assert.rejects(desk.send('Préparer un test.',{profile:'eco',budget:0,team:false}),/budget/);
  await desk.send('Préparer un test.');
  assert.equal(request.model,'haiku');
  assert.equal(request.maxBudgetUsd,0.25);
  assert.equal(request.maxTurns,8);
  assert.ok(request.disallowedTools.includes('Agent'));
  desk.receive(desk.run,{type:'result',subtype:'error_max_budget_usd',is_error:true,total_cost_usd:0.26});
  assert.match(desk.snapshot().error,/Budget estimé atteint/);
  assert.equal(desk.snapshot().costUsd,0.26);
  assert.equal(desk.snapshot().sessionId,'');
});
