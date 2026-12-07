import { dayKey, fromDay } from './model.mjs';

const text=(label,max=180,required=true)=>({label,max,required});
const long=(label,required=true)=>({...text(label,2000,required),multiline:true});
const date=(label)=>({label,date:true});
const number=(label,min=0,max=1_000_000,step=1)=>({label,min,max,step});
const choose=(label,options)=>({label,options});
const link=(label,kind,required=false)=>({label,link:kind,required});
const title=text('Nom de la fiche');
const proof=link('Preuve du cahier','proofs');
const note=link('Document lié','notes');
const segment=text('Public ou segment');
const channel=choose('Canal',{site:'Site',email:'Courriel',social:'Réseaux sociaux',direct:'Contact direct',event:'Événement',other:'Autre'});
const state=choose('État',{todo:'À faire',going:'En cours',done:'Terminé',blocked:'Bloqué'});
const currency=choose('Devise',{EUR:'EUR',USD:'USD',CAD:'CAD',CHF:'CHF',GBP:'GBP'});
const content=text('Sujet');

export const ventureGroups={test:'Comprendre le marché',launch:'Préparer le lancement',sales:'Suivre les clients',market:'Faire connaître le projet'};
export const ventureTools={
  problems:{group:'test',title:'Problèmes clients',add:'Décrire un problème',fields:{title:text('Frustration'),segment,
    situation:long('Situation observée'),effect:long('Conséquence'),proof}},
  interviews:{group:'test',title:'Entretiens',add:'Noter un entretien',fields:{title:text('Intitulé'),participant:text('Personne ou source'),
    day:date('Date'),questions:long('Questions ouvertes, une par ligne'),answers:long('Réponses et citations'),note}},
  invitations:{group:'test',title:'Recruter des participants',add:'Suivre une invitation',fields:{title:text('Participant'),segment,channel,
    state:choose('Réponse',{invite:'À inviter',sent:'Invitation envoyée',yes:'A accepté',no:'A décliné'}),day:date('Prochain contact ou entretien'),context:long('Contexte',false)}},
  values:{group:'test',title:'Propositions de valeur',add:'Écrire une proposition',fields:{title:text('Titre'),segment,need:long('Besoin du public'),
    promise:long('Promesse concrète'),alternative:long('Alternative utilisée aujourd’hui',false),proof}},
  pages:{group:'test',title:'Préinscriptions',add:'Maquetter une page',fields:{title:text('Titre de la page'),promise:long('Promesse affichée'),
    cta:text('Texte du bouton',72),context:long('Informations demandées au visiteur',false)}},
  phases:{group:'launch',title:'Plan de lancement',add:'Préparer une étape',fields:{title:text('Phase'),owner:text('Responsable'),day:date('Échéance'),
    work:long('Travaux à faire'),validation:long('Validation attendue'),state}},
  pilots:{group:'launch',title:'Pilote',add:'Ajouter une condition du pilote',fields:{title:text('Élément du pilote'),owner:text('Responsable'),
    success:long('Condition de réussite'),blocker:long('Obstacle principal',false),state}},
  canvas:{group:'launch',title:'Canvas d’activité',add:'Relier un élément à sa preuve',fields:{title:text('Élément du modèle'),part:choose('Partie du modèle',
    {partners:'Partenaires',resources:'Ressources',revenue:'Revenus',channel:'Canaux',value:'Valeur',cost:'Coûts'}),description:long('Description'),
    proof:link('Preuve du cahier','proofs',true)}},
  suppliers:{group:'launch',title:'Dépendances fournisseurs',add:'Renseigner une prestation',fields:{title:text('Prestation'),supplier:text('Fournisseur'),
    fallback:long('Solution de remplacement',false),impact:long('Impact en cas d’arrêt'),note}},
  cohorts:{group:'launch',title:'Cohortes clients',add:'Ajouter une cohorte',fields:{title,day:date('Date d’arrivée'),
    joined:number('Arrivées',1),active7:number('Actifs à 7 jours'),active30:number('Actifs à 30 jours'),context:long('Contexte',false)}},
  prices:{group:'launch',title:'Décisions de prix',add:'Noter une décision de prix',fields:{title:text('Offre ou variante'),day:date('Date de décision'),currency,
    before:number('Ancien tarif',0,1e8,.01),after:number('Tarif retenu',0,1e8,.01),reason:long('Raison et contexte'),measure:long('Mesure à l’appui'),proof}},
  contacts:{group:'sales',title:'Prospects',add:'Ajouter un prospect',fields:{title:text('Nom ou organisation'),origin:text('Origine du contact'),
    context:long('Pourquoi ce contact est pertinent'),contact:text('Coordonnée de contact',250,false),note}},
  deals:{group:'sales',title:'Opportunités',add:'Créer une opportunité',fields:{title:text('Nom de l’opportunité'),contact:link('Prospect','contacts'),
    stage:link('Étape','stages',true),amount:number('Montant estimé',0,1e8,.01),currency,day:date('Prochaine échéance'),next:long('Prochaine action',false)}},
  products:{group:'sales',title:'Catalogue',add:'Ajouter une variante produit',fields:{title:text('Produit'),variant:text('Nom de la variante'),
    options:long('Options, tailles ou couleurs'),amount:number('Prix unitaire HT',0,1e8,.01),currency,note}},
  onboarding:{group:'sales',title:'Accueil des clients',add:'Préparer un dossier d’accueil',fields:{title:text('Client et dossier'),owner:text('Personne référente'),
    tasks:long('Étapes à faire, une par ligne'),access:long('Accès à demander ou vérifier'),documents:long('Documents à réunir'),note}},
  quotes:{group:'sales',title:'Devis',add:'Préparer un devis',fields:{title:text('Nom du devis'),client:text('Client ou organisation'),currency,
    day:date('Date de création'),valid:date('Valable jusqu’au'),terms:long('Conditions convenues'),tax:number('Taux de taxe (%)',0,100,.01)}},
  campaigns:{group:'market',title:'Calendrier des campagnes',add:'Programmer une publication',fields:{title:content,day:date('Date de publication'),channel,
    owner:text('Responsable'),state,note}},
  briefs:{group:'market',title:'Briefs de contenu',add:'Préparer un brief',fields:{title:content,segment,objective:long('Objectif mesurable'),
    tone:text('Ton recherché'),format:text('Format du support'),cta:text('Appel à l’action'),note}},
  funnels:{group:'market',title:'Conversions par canal',add:'Relever les conversions',fields:{title:text('Période ou campagne'),day:date('Date du relevé'),channel,
    visits:number('Visites'),requests:number('Demandes'),sales:number('Ventes')}},
};

export const listLines=value=>String(value??'').split('\n').map(line=>line.trim()).filter(Boolean).slice(0,40);
const trim=(value,max=200)=>String(value??'').trim().slice(0,max);
const day=value=>/^\d{4}-\d{2}-\d{2}$/.test(value)&&dayKey(fromDay(value))===value;
const validId=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
const cash=value=>Math.round(Number(value)*100);
const known=(value,config)=>Object.hasOwn(config,value);
export const defaults=[{id:'découverte',label:'Découverte'},{id:'proposition',label:'Proposition'},{id:'accord',label:'Accord'}];
const defaultStages=defaults.map(({id,label})=>({id:id.normalize('NFD').replace(/\p{M}/gu,''),label}));

export function newVentureEntry(tool,values,id) {
  const schema=ventureTools[tool]?.fields;
  if(!schema||!validId(id)) throw new Error('Choisis une fiche du projet.');
  const result={id};
  for(const [key,field] of Object.entries(schema)) {
    const value=trim(values[key],field.max||600);
    if(!value) {
      if(field.required!==false) throw new Error('Renseigne « '+field.label+' ».');
      result[key]='';continue;
    }
    let next=value;
    if(field.date&&!day(value)) throw new Error('Vérifie la date.');
    if(field.options&&!known(value,field.options)) throw new Error('Choisis « '+field.label+' ».');
    if(field.min!==undefined) {
      next=Number(value.replace(',','.'));
      if(!Number.isFinite(next)||next<field.min||next>field.max||(field.step===1&&!Number.isInteger(next))) throw new Error('Vérifie « '+field.label+' ».');
      if(field.step===.01) next=cash(next)/100;
    }
    result[key]=next;
  }
  if(tool==='cohorts'&&(result.active7>result.joined||result.active30>result.joined)) throw new Error('Les clients actifs ne peuvent pas dépasser les arrivées.');
  if(tool==='funnels'&&(result.requests>result.visits||result.sales>result.requests)) throw new Error('Les ventes, demandes et visites doivent être dans l’ordre du parcours.');
  if(tool==='quotes'&&result.valid<result.day) throw new Error('La validité précède la création du devis.');
  if(tool==='pages') {
    result.views=Math.max(0,Math.min(1_000_000,Number(values.views)||0));
    result.signups=Array.isArray(values.signups)?values.signups.slice(0,300).flatMap(row=>{
      const contact=trim(row?.contact,200);
      return contact&&day(row.day)?[{contact,day:row.day}]:[];
    }):[];
  }
  if(tool==='onboarding') result.done=Array.isArray(values.done)?values.done.filter(value=>listLines(result.tasks).includes(value)).slice(0,40):[];
  if(tool==='quotes') result.lines=Array.isArray(values.lines)?values.lines.slice(0,80).flatMap(row=>{
    const label=trim(row?.label),quantity=Number(row?.quantity),unit=Number(row?.unit);
    return validId(row?.id)&&label&&Number.isFinite(quantity)&&quantity>0&&quantity<=1e5&&unit>=0&&unit<=1e8?
      [{id:row.id,label,quantity,unit:cash(unit)/100}]:[];
  }):[];
  return result;
}

export function ventureData(source) {
  const rows=Object.fromEntries(Object.keys(ventureTools).map(tool=>[tool,(Array.isArray(source?.[tool])?source[tool]:[]).slice(0,300)
    .flatMap(row=>{try {return [newVentureEntry(tool,row,row.id)];}catch{return [];}})]));
  const stages=Array.isArray(source?.stages)?source.stages.slice(0,12).filter(row=>validId(row?.id)&&trim(row.label,90)):
    defaultStages;
  return {...rows,stages:stages.length?stages:defaultStages};
}

export function updateStageNames(data,labels,makeId) {
  const distinct=[...new Set(listLines(labels).map(label=>trim(label,90)))];
  if(!distinct.length||distinct.length>12) throw new Error('Renseigne entre une et douze étapes du pipeline.');
  const stages=distinct.map((label,index)=>({id:data.stages.find(row=>row.label===label)?.id||
    (data.stages[index]&&!distinct.includes(data.stages[index].label)?data.stages[index].id:makeId()),label}));
  const ids=new Set(stages.map(row=>row.id));
  const deals=data.deals.map(row=>ids.has(row.stage)?row:{...row,stage:stages[0].id});
  return {...data,stages,deals};
}

export const rate=(value,base)=>base?Math.round(value/base*1000)/10:0;
export const money=(value,currency='EUR')=>new Intl.NumberFormat('fr-FR',{style:'currency',currency}).format(value);
export function quoteTotal(quote) {
  const net=quote.lines.reduce((sum,row)=>sum+Math.round(cash(row.unit)*row.quantity),0);
  const tax=Math.round(net*quote.tax/100);
  return {net:net/100,tax:tax/100,total:(net+tax)/100};
}
export function channelsReport(rows) {
  const channels=new Map();
  for(const row of rows) {
    if(!channels.has(row.channel)) channels.set(row.channel,{label:channel.options[row.channel],visits:0,requests:0,sales:0});
    const group=channels.get(row.channel);
    for(const key of ['visits','requests','sales']) group[key]+=row[key];
  }
  return [...channels.values()];
}
export function quoteText(quote) {
  const totals=quoteTotal(quote),total=value=>money(value,quote.currency);
  return ['# '+quote.title,'','Client · '+quote.client,'Émis le '+quote.day,'Valable jusqu’au '+quote.valid,'',
    ...quote.lines.map(row=>'- '+row.label+' · '+row.quantity+' × '+total(row.unit)+' · '+total(cash(row.unit*row.quantity)/100)),
    '', 'Total HT · '+total(totals.net),'Taxe '+quote.tax+' % · '+total(totals.tax),'Total · '+total(totals.total),'','## Conditions','',quote.terms,''].join('\n');
}
