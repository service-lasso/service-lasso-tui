package app

import (
 "context"
 "encoding/json"
 "net/http"
 "net/http/httptest"
 "testing"

 "github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorPlanlessQueueRowDraftsProjectionCASReview(t *testing.T){
 _,discovery,_:=terminalRefreshFixture(t);binding:=selectedOperatorTestContext("a")
 rows:=[]api.OperatorQueueRow{
  {RowID:"open-row",ServiceID:"root",Kind:"manual",Status:"open",Severity:"info",CreatedAt:"2026-10-08T00:00:00.000Z",Summary:"open"},
  {RowID:"done-row",ServiceID:"root",Kind:"manual",Status:"acknowledged",Severity:"info",CreatedAt:"2026-10-08T00:00:00.000Z",Summary:"done"},
 }
 model:=operatorModel{epoch:1,service:"root",journey:"queue",binding:binding,discovery:&discovery,queue:operatorPageState[api.OperatorQueueRow]{Revision:"revision",Expiry:"2099-10-08T00:00:00.000Z",Rows:rows}}
 model.acceptPageSelection(model.ticket());model.beginEdit()
 if model.draft.Action!="queue_acknowledge"||model.draft.Text!="acknowledge"||model.draft.Expected!="revision"||model.draft.QueueRow==nil||model.draft.QueueRow.RowID!="open-row"{t.Fatal("planless open queue row did not draft an acknowledgement")}
 model.draft=operatorDraft{};model.activityShortcutAction="queue_defer";model.beginActivityShortcut()
 if model.draft.Action!="queue_defer"||model.draft.Text!=""{t.Fatal("Activity defer selection did not create a defer draft")}
 model.draft=operatorDraft{};model.row=1;model.beginEdit()
 if model.draft.Action!=""{t.Fatal("acknowledged queue row opened a write draft")}
}

func TestOperatorInboxDirectReadRepeatsDraftPage(t *testing.T){
 binding:=selectedOperatorTestContext("a");_,discovery,_:=terminalRefreshFixture(t)
 discovery.Capabilities[0]=api.OperatorCapability{ID:"inbox_mark_read",Availability:api.OperatorAvailability{Supported:true,Available:true},RequiredProfile:"operator",RequiredScopes:[]string{"service-lasso:read","service-lasso:config:write"},ConfirmationPolicy:"none",BindingRequirements:[]string{"projection_revision"}}
 discovery.Capabilities=append(discovery.Capabilities,api.OperatorCapability{ID:"read_inbox",Availability:api.OperatorAvailability{Supported:true,Available:true},RequiredProfile:"observer",RequiredScopes:[]string{"service-lasso:read"},ConfirmationPolicy:"none",BindingRequirements:[]string{}})
 if !discovery.Valid(){t.Fatal("projection CAS discovery fixture invalid")}
 row:=api.OperatorInboxRow{RowID:"original-row",ServiceID:"root",Kind:"service",Source:"runtime",Severity:"info",Status:"unread",Visibility:"visible",CreatedAt:"2026-10-08T00:00:00.000Z",Summary:"original",CapabilityIDs:[]string{"inbox_mark_read"}}
 pages,patches:=0,0
 server:=httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter,r *http.Request){
  switch r.URL.Path{
  case "/api/operator/v2/inbox":
   // Core binds sourceRevision to this exact query; any other page is a different revision.
   revision:="revision"
   if r.URL.Query().Get("filter")!="unread"||r.URL.Query().Get("serviceId")!="root"{revision="projection-other"}else{pages++}
   page:=api.OperatorPage[api.OperatorInboxRow]{SnapshotID:"snapshot",SourceRevision:revision,Rows:[]api.OperatorInboxRow{row},ExpiresAt:"2099-10-08T00:00:00.000Z"};json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[api.OperatorInboxRow]]{ContractVersion:api.OperatorContract,RequestID:"request",GeneratedAt:"2026-10-08T00:00:00.000Z",Data:page})
  case "/api/operator/v2/reconciliation-context":json.NewEncoder(w).Encode(struct{ContractVersion string `json:"contractVersion"`;Context api.OperatorContext `json:"context"`}{"service-lasso-durable-reconciliation-context.v1",binding})
  case "/api/operator/v2/discovery":json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorDiscovery]{ContractVersion:api.OperatorContract,RequestID:"request",GeneratedAt:"2026-10-08T00:00:00.000Z",Data:discovery})
  case "/api/operator/v2/inbox/original-row":
   var body struct{ExpectedRevision string `json:"expectedRevision"`;Op string `json:"op"`};if r.Method!="PATCH"||json.NewDecoder(r.Body).Decode(&body)!=nil||body.ExpectedRevision!="revision"||body.Op!="mark_read"{t.Error("unexpected inbox write");w.WriteHeader(400);return};patches++
   json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorInboxMutation]{ContractVersion:api.OperatorContract,RequestID:"request",GeneratedAt:"2026-10-08T00:00:00.000Z",Data:api.OperatorInboxMutation{RowID:row.RowID,SourceRevision:"revision-after",Status:"read",Visibility:"visible"}})
  default:t.Error("unrelated request");w.WriteHeader(400)
  }
 }));defer server.Close();client,err:=api.NewClient(server.URL,server.Client(),"source-token");if err!=nil{t.Fatal(err)}
 model:=operatorModel{ctx:context.Background(),client:client,epoch:1,service:"root",journey:"inbox",binding:binding,discovery:&discovery,filters:map[string]string{"inbox":"unread"}}
 command:=model.load(nil);if command==nil{t.Fatal("missing filtered inbox read")};loaded:=command().(operatorLoaded);if loaded.Err!=nil{t.Fatal(loaded.Err)};updated,_:=model.Update(loaded);model=updated.(operatorModel)
 model.beginEdit();if model.draft.Action!="inbox_mark_read"||model.draft.ReadFilter!="unread"{t.Fatal("filtered inbox draft missing")};model.draft.Review=true
 command=model.submitDirect();if command==nil{t.Fatal("filtered direct write blocked")};reply:=command().(operatorDirectResult)
 if reply.Err!=nil||!reply.Dispatched||pages!=2||patches!=1{t.Fatalf("fresh read did not repeat the draft page: err=%v pages=%d patches=%d",reply.Err,pages,patches)}
}
