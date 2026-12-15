// Démo Web 0.8.2, même nom accessible que la correction native 0.8.3.
// Le libellé visible vient en premier, la date complète est lue en complément.
const view=document.querySelector('#content-view')
function announceDates(){
  const days=view.querySelectorAll('button.today-week-day[aria-label]')
  for(const button of days){
    const detail=document.createElement('span')
    detail.className='atlas-visually-hidden'
    detail.textContent=' · '+button.getAttribute('aria-label')
    button.removeAttribute('aria-label')
    button.append(detail)
  }
}
if(view){
  announceDates()
  new MutationObserver(announceDates).observe(view,{childList:true})
}
