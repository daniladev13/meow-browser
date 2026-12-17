const test=require('node:test'), assert=require('node:assert/strict')
const {webURL,shortcut}=require('../electron/policy.cjs')
test('Only plain HTTP(S) URLs reach a page view',()=>{
 for(const url of ['meow://settings','file:///C:/','javascript:void(0)','data:text/plain,hi','https://u:p@example.com',null,'not a URL'])assert.equal(webURL(url),'')
 assert.equal(webURL('https://example.org'),'https://example.org/')
 assert.equal(webURL('http://localhost:8080/a'),'http://localhost:8080/a')
})
test('Browser keys do not intercept ordinary typing',()=>{
 for(const [key,expected] of Object.entries({l:'address',w:'close',r:'reload',t:'new'})){
  assert.equal(shortcut({type:'keyDown',key,control:true}),expected)
  assert.equal(shortcut({type:'keyDown',key}),'')
 }
 assert.equal(shortcut({type:'keyDown',key:'T',control:true,shift:true}),'reopen')
})
test('Tab navigation in both directions',()=>{
 const input={type:'keyDown',key:'Tab',control:true}
 assert.equal(shortcut(input),'next')
 assert.equal(shortcut({...input,shift:true}),'previous')
 assert.equal(shortcut({...input,control:false}),'')
})
