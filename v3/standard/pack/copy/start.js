(function(){
var all=document.querySelectorAll(".in"),p=navigator.platform+" "+navigator.userAgent,o=/Win/.test(p)?"win":/Mac/.test(p)?"mac":/Linux/.test(p)&&!/Android/.test(p)?"linux":""
function own(l){l=l.toLowerCase();if(/^zh/.test(l))return/hant|tw|hk|mo/.test(l)?"zh-Hant":"zh-Hans";return l.split("-")[0]}
function title(){var e=document.getElementById(location.hash.slice(1))||document.getElementById("en");document.title=e.dataset.title+" \u00b7 333";document.documentElement.lang=e.lang}
if(!location.hash)(navigator.languages||[navigator.language]).some(function(l){var c=own(l);if(!document.getElementById(c))return false;if(c!="en")location.replace("#"+c);return true})
document.querySelectorAll('[data-os="'+o+'"]').forEach(function(d){d.open=true})
addEventListener("hashchange",title);title()
})()
