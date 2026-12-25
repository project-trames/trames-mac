// SPDX-License-Identifier: GPL-3.0-or-later
#import "manager-ui.h"
void TramesManagerLoadActions(void) {}

static NSTextField *input(NSString *value,NSString *placeholder){NSTextField *f=[NSTextField new];f.stringValue=value?:@"";f.placeholderString=placeholder;[f.widthAnchor constraintGreaterThanOrEqualToConstant:280].active=YES;return f;}
static NSAlert *dialog(NSString *title,NSString *help){NSAlert *a=[NSAlert new];a.messageText=T(title);a.informativeText=T(help);[a addButtonWithTitle:T(@"Continue")];[a addButtonWithTitle:T(@"Cancel")];return a;}
static NSView *accessory(NSArray *rows,CGFloat width){NSStackView *s=TMStack(rows,YES);s.alignment=NSLayoutAttributeWidth;NSView *v=[[NSView alloc]initWithFrame:NSMakeRect(0,0,width,MAX(70,rows.count*65))];TMPin(s,v,0);return v;}
static NSString *askName(NSString *title){NSAlert *a=dialog(title,@"Use letters, numbers, '-' or '_'. Existing environments are never replaced.");NSTextField *f=input(@"",T(@"Environment name"));a.accessoryView=accessory(@[f],370);[a.window setInitialFirstResponder:f];return [a runModal]==NSAlertFirstButtonReturn?f.stringValue:nil;}
static NSURL *pick(NSString *message,BOOL directories){NSOpenPanel *p=[NSOpenPanel openPanel];p.canChooseFiles=!directories;p.canChooseDirectories=directories;p.message=T(message);return [p runModal]==NSModalResponseOK?p.URL:nil;}
void TMEditFile(NSString *path){NSURL *url=[NSURL fileURLWithPath:path];NSWorkspace *w=NSWorkspace.sharedWorkspace;NSURL *app=[w URLForApplicationToOpenURL:url]?:[w URLForApplicationWithBundleIdentifier:@"com.apple.TextEdit"];if(app)[w openURLs:@[url] withApplicationAtURL:app configuration:[NSWorkspaceOpenConfiguration configuration] completionHandler:nil];else [w openURL:url];}
static void showTextSheet(NSWindow *window,NSString *title,NSString *subtitle,NSString *body){
    NSAlert *a=[NSAlert new];a.messageText=title?:@"";a.informativeText=subtitle?:@"";
    NSTextView *text=[[NSTextView alloc]initWithFrame:NSMakeRect(0,0,580,390)];text.string=body?:@"";text.editable=NO;text.font=[NSFont monospacedSystemFontOfSize:12 weight:NSFontWeightRegular];
    NSScrollView *scroll=[[NSScrollView alloc]initWithFrame:text.frame];scroll.documentView=text;TMConfigureScroll(scroll);a.accessoryView=scroll;
    [a beginSheetModalForWindow:window completionHandler:nil];
}

@interface TMCreateController : NSWindowController
@property(weak) TramesManager *manager;
@property NSStackView *body;
@property NSTextField *name;
@property NSPopUpButton *sourceKind;
@property NSTextField *source;
@property NSPopUpButton *boot;
@property NSPopUpButton *packages;
@property NSButton *clipboard;
@property NSComboBox *cpus;
@property NSComboBox *memory;
@property NSTextField *errorLabel;
@property NSString *kind;
@end
@implementation TMCreateController
- (instancetype)initWithManager:(TramesManager *)manager {
    NSPanel *panel=[[NSPanel alloc]initWithContentRect:NSMakeRect(0,0,520,420) styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    if((self=[super initWithWindow:panel])){
        self.manager=manager;self.kind=@"alpine";
        self.name=input(@"",T(@"Environment name"));[self.name.widthAnchor constraintEqualToConstant:230].active=YES;
        self.sourceKind=[[NSPopUpButton alloc]initWithFrame:NSZeroRect pullsDown:NO];
        NSArray *choices=@[
            @[@"alpine",@"Alpine Linux"],
            @[@"debian",@"Debian Linux"],
            @[@"android",@"Android (Waydroid)"],
            @[@"custom",@"Custom ARM64 rootfs"],
            @[@"profile",@"From a TOML profile"],
            @[@"backup",@"Restore a backup"],
        ];
        for(NSArray *choice in choices){[self.sourceKind addItemWithTitle:T(choice[1])];self.sourceKind.lastItem.representedObject=choice[0];}
        self.sourceKind.target=self;self.sourceKind.action=@selector(kindChanged:);[self.sourceKind.widthAnchor constraintEqualToConstant:230].active=YES;
        self.source=input(@"",T(@"Choose a file or directory…"));self.source.editable=NO;[self.source.widthAnchor constraintEqualToConstant:230].active=YES;
        self.boot=[[NSPopUpButton alloc]initWithFrame:NSZeroRect pullsDown:NO];[self.boot addItemsWithTitles:@[@"shell",@"systemd"]];[self.boot.widthAnchor constraintEqualToConstant:230].active=YES;
        self.packages=[[NSPopUpButton alloc]initWithFrame:NSZeroRect pullsDown:NO];[self.packages addItemsWithTitles:@[T(@"Daily tools (default)"),T(@"Daily + development tools"),T(@"Minimal base only")]];[self.packages.widthAnchor constraintEqualToConstant:230].active=YES;
        self.cpus=TMResourceCombo(@"resources.cpus",@"all");self.memory=TMResourceCombo(@"resources.memory",@"auto");
        self.clipboard=[NSButton checkboxWithTitle:T(@"Allow clipboard access on this Mac") target:nil action:nil];self.clipboard.state=NSControlStateValueOn;
        self.errorLabel=TMLabel(@"",12,NO);self.errorLabel.textColor=NSColor.systemRedColor;self.errorLabel.hidden=YES;
        self.body=TMStack(@[],YES);self.body.alignment=NSLayoutAttributeWidth;self.body.spacing=14;self.body.edgeInsets=NSEdgeInsetsMake(20,22,18,22);
        TMPin(self.body,panel.contentView,0);panel.title=T(@"New Environment");panel.becomesKeyOnlyIfNeeded=NO;[self render];
        [panel setInitialFirstResponder:self.name];
    }
    return self;
}
- (void)render {
    for(NSView *v in self.body.arrangedSubviews.copy){[self.body removeArrangedSubview:v];[v removeFromSuperview];}
    [self.body addArrangedSubview:TMLabel(T(@"New Environment"),18,NO)];
    NSMutableArray *mainRows=[NSMutableArray arrayWithObjects:
        TMRow(@"Environment name",@"",self.name),
        TMRow(@"Source",@"",self.sourceKind),
        nil];
    if([@[@"custom",@"android",@"profile",@"backup"] containsObject:self.kind]){
        self.source.placeholderString=[self.kind isEqual:@"android"]?T(@"Built-in download (GitHub Release)"):T(@"Choose a file or directory…");
        NSStackView *picker=TMStack(@[self.source,TMButtonMake(@"Choose…",self,@selector(choose:),nil)],NO);picker.spacing=8;
        NSString *help=[self.kind isEqual:@"android"]?@"Leave empty to download the built-in Android 13 adapter package and official Waydroid images automatically, or choose a local package.":@"Choose an ARM64 rootfs, TOML profile or Trames backup.";
        [mainRows addObject:TMRow([self.kind isEqual:@"android"]?@"Adapter package (optional)":@"File or folder",help,picker)];
    }
    if([self.kind isEqual:@"debian"]){
        [mainRows addObject:TMRow(@"Boot mode",@"",self.boot)];
        [mainRows addObject:TMRow(@"Debian tools",@"",self.packages)];
    }
    [self.body addArrangedSubview:TMGroup(mainRows)];
    if(![@[@"profile",@"backup"] containsObject:self.kind]){
        [self.body addArrangedSubview:TMGroup(@[
            TMRow(@"CPU cores",@"all, or a positive core count",self.cpus),
            TMRow(@"Memory",@"auto shares host memory; a size is a demand-backed limit",self.memory),
        ])];
    }
    [self.body addArrangedSubview:self.clipboard];
    [self.body addArrangedSubview:TMLabel(T(@"Host permissions follow your local defaults and can be changed in Host Interop. Shared folders can be authorized later."),11,YES)];
    if(!self.errorLabel.hidden)[self.body addArrangedSubview:self.errorLabel];
    TMButton *cancelBtn=TMButtonMake(@"Cancel",self,@selector(cancel:),nil);cancelBtn.keyEquivalent=@"\033";
    TMButton *createBtn=TMButtonMake(@"Create Environment",self,@selector(submit:),nil);createBtn.keyEquivalent=@"\r";
    NSView *actionGap=[NSView new];[actionGap setContentHuggingPriority:1 forOrientation:NSLayoutConstraintOrientationHorizontal];
    [self.body addArrangedSubview:TMStack(@[actionGap,cancelBtn,createBtn],NO)];
    [self.window.contentView layoutSubtreeIfNeeded];
    NSSize fit=self.body.fittingSize;
    [self.window setContentSize:NSMakeSize(520,MAX(320,fit.height))];
}
- (void)kindChanged:(NSPopUpButton *)sender{self.kind=sender.selectedItem.representedObject;self.source.stringValue=@"";self.errorLabel.hidden=YES;[self render];}
- (void)choose:(id)sender{(void)sender;NSOpenPanel *p=[NSOpenPanel openPanel];p.canChooseDirectories=[self.kind isEqual:@"custom"];p.canChooseFiles=YES;if([p runModal]==NSModalResponseOK){self.source.stringValue=p.URL.path;self.errorLabel.hidden=YES;[self render];}}
- (void)cancel:(id)sender{(void)sender;[self.manager.window endSheet:self.window];[self close];self.manager.createController=nil;}
- (void)submit:(id)sender {
    (void)sender;
    NSString *n=[self.name.stringValue stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    NSCharacterSet *allowed=[NSCharacterSet characterSetWithCharactersInString:@"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_"];
    if(!n.length||n.length>40||[n rangeOfCharacterFromSet:allowed.invertedSet].location!=NSNotFound){
        self.errorLabel.stringValue=T(@"Use letters, numbers, '-' or '_' (1–40 characters).");self.errorLabel.hidden=NO;[self render];NSBeep();return;
    }
    if([@[@"custom",@"profile",@"backup"] containsObject:self.kind]&&!self.source.stringValue.length){
        self.errorLabel.stringValue=T(@"Choose a source file or directory first.");self.errorLabel.hidden=NO;[self render];NSBeep();return;
    }
    NSMutableArray *args=[NSMutableArray arrayWithArray:@[@"env",@"create",n]];
    if([self.kind isEqual:@"backup"])args=[NSMutableArray arrayWithArray:@[@"env",@"restore",n,self.source.stringValue]];
    else if([self.kind isEqual:@"profile"])[args addObjectsFromArray:@[@"--config",self.source.stringValue,@"--new-identity"]];
    else {
        if([self.kind isEqual:@"custom"])[args addObjectsFromArray:@[@"--rootfs",self.source.stringValue]];
        else [args addObjectsFromArray:@[@"--distro",self.kind]];
        if([self.kind isEqual:@"android"] && self.source.stringValue.length)[args addObjectsFromArray:@[@"--rootfs",self.source.stringValue]];
        if(![self.kind isEqual:@"android"])[args addObjectsFromArray:@[@"--init",[self.kind isEqual:@"debian"]?self.boot.titleOfSelectedItem:@"shell"]];
        [args addObjectsFromArray:@[@"--cpus",TMString(TMResourceValue(self.cpus)),@"--memory",TMString(TMResourceValue(self.memory))]];
        if([self.kind isEqual:@"debian"])[args addObjectsFromArray:@[@"--packages",@[@"standard",@"development",@"minimal"][self.packages.indexOfSelectedItem]]];
    }
    TramesManager *manager=self.manager;BOOL clipboard=self.clipboard.state==NSControlStateValueOn;[self cancel:nil];manager.pendingSelectionName=n;
    NSString *key=[@"create:" stringByAppendingString:n];
    [manager run:args owner:key name:n title:T(@"Creating environment and preparing tools…") quiet:NO input:nil completion:^(NSString *out,int code){(void)out;if(!code){manager.pendingSelectionName=n;if(!clipboard)[manager run:@[@"env",@"grant",n,@"clipboard",@"off"] owner:[@"grant:" stringByAppendingString:n] name:n title:T(@"Saving host grant…") quiet:NO input:nil completion:nil];}}];
}
@end

@interface TMPortsController : NSWindowController <NSTableViewDataSource,NSTableViewDelegate>
@property(weak) TramesManager *manager;
@property NSString *key;
@property NSArray<NSDictionary *> *initialRules;
@property NSMutableArray<NSMutableDictionary *> *rules;
@property NSTableView *table;
@end
@implementation TMPortsController
- (NSInteger)numberOfRowsInTableView:(NSTableView *)table{(void)table;return self.rules.count;}
- (id)tableView:(NSTableView *)table objectValueForTableColumn:(NSTableColumn *)column row:(NSInteger)row{(void)table;return self.rules[row][column.identifier];}
- (void)tableView:(NSTableView *)table setObjectValue:(id)value forTableColumn:(NSTableColumn *)column row:(NSInteger)row{
    (void)table;
    if([column.identifier isEqual:@"guest"]){
        NSInteger port=[value integerValue];
        if(port>=1 && port<=65535)self.rules[row][@"guest"]=@(port);
        else NSBeep();
    }else if([column.identifier isEqual:@"protocol"]){
        NSString *proto=[[TMString(value) lowercaseString] stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
        if([proto isEqual:@"tcp"] || [proto isEqual:@"udp"])self.rules[row][@"protocol"]=proto;
        else NSBeep();
    }else{
        self.rules[row][column.identifier]=value;
    }
}
- (void)add:(id)sender{(void)sender;[self.rules addObject:[@{@"protocol":@"tcp",@"host":@"127.0.0.1:8080",@"guest":@80} mutableCopy]];[self.table reloadData];}
- (void)remove:(id)sender{(void)sender;if(self.table.selectedRow>=0){[self.rules removeObjectAtIndex:self.table.selectedRow];[self.table reloadData];}}
- (void)cancel:(id)sender{(void)sender;[self.manager.window endSheet:self.window];[self close];self.manager.createController=nil;}
- (void)save:(id)sender{(void)sender;[self.window makeFirstResponder:nil];if(![self.rules isEqual:self.initialRules])[self.manager change:@"network.publish" value:[self.rules copy]];[self cancel:nil];[self.manager render];}
@end

@implementation TramesManager (Actions)
- (void)create:(id)sender{(void)sender;if(self.createController)return;TMCreateController *c=[[TMCreateController alloc]initWithManager:self];self.createController=c;[self.window beginSheet:c.window completionHandler:nil];}
- (void)start:(id)sender{
    (void)sender;NSString *n=[self selected];if(!n)return;NSDictionary *r=[self selectedRow];NSString *key=self.selectedKey;
    if([r[@"state"] hasPrefix:@"running"])[self operation:@[@"env",@"terminal",n] title:[TMValue(r,@"config.environment.type") isEqual:@"android"]?T(@"Opening environment…"):T(@"Opening Terminal…")];
    else {__weak TramesManager *weakSelf=self;[self run:@[@"env",@"start",n] owner:key name:n title:T(@"Starting environment…") quiet:NO input:nil completion:^(NSString *out,int code){(void)out;if(!code)[weakSelf.pendingRestart removeObject:key];}];}
}
- (void)startGuestKernel:(id)sender {
    (void)sender;NSDictionary *r=[self selectedRow];NSString *n=r[@"name"],*key=self.selectedKey;if(!n||![r[@"config"] isKindOfClass:NSDictionary.class])return;
    NSAlert *a=dialog(@"Start with Guest Kernel",@"Starts this environment on the resident HVF Guest kernel. Leave CPU and memory empty to follow environment settings automatically.");
    NSPopUpButton *net=[[NSPopUpButton alloc]initWithFrame:NSZeroRect pullsDown:NO];
    for(NSArray *item in @[@[@"--outbound",@"Outbound"],@[@"--host",@"Host"],@[@"--offline",@"Offline"]]){[net addItemWithTitle:T(item[1])];net.lastItem.representedObject=item[0];}
    NSTextField *cpus=input(@"",T(@"Automatic"));NSTextField *mem=input(@"",T(@"Automatic"));
    NSButton *shares=[NSButton checkboxWithTitle:T(@"Allow shared host folders") target:nil action:nil];
    a.accessoryView=accessory(@[TMRow(@"Guest network",@"",net),TMRow(@"CPU cores",@"",cpus),TMRow(@"Memory (MiB)",@"",mem),shares],460);
    if([a runModal]!=NSAlertFirstButtonReturn)return;
    NSMutableArray *args=[NSMutableArray arrayWithArray:@[@"env",@"start",n,@"--kernel",@"guest",net.selectedItem.representedObject]];
    if(shares.state==NSControlStateValueOn)[args addObject:@"--shares"];
    NSString *c=[cpus.stringValue stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    if(c.length)[args addObjectsFromArray:@[@"--cpus",c]];
    NSString *m=[mem.stringValue stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    if(m.length)[args addObjectsFromArray:@[@"--memory-mib",m]];
    __weak TramesManager *weakSelf=self;
    [self run:args owner:key name:n title:T(@"Starting environment…") quiet:NO input:nil completion:^(NSString *out,int code){(void)out;if(!code)[weakSelf.pendingRestart removeObject:key];}];
}
- (void)restart:(id)sender{
    (void)sender;NSString *n=[self selected],*key=self.selectedKey;
    if(n&&[self confirm:@"Restart environment?" message:@"This restarts its terminals and services. Saved settings apply after restart."]){
        __weak TramesManager *weakSelf=self;
        [self run:@[@"env",@"restart",n] owner:key name:n title:T(@"Restarting environment…") quiet:NO input:nil completion:^(NSString *out,int code){(void)out;if(!code)[weakSelf.pendingRestart removeObject:key];}];
    }
}
- (void)rename:(id)sender{
    (void)sender;NSString *n=[self selected],*key=self.selectedKey;if(!n)return;
    NSString *target=askName(@"Rename Environment");
    if(!target.length||[target isEqual:n])return;
    self.pendingSelectionName=target;
    [self run:@[@"env",@"rename",n,target] owner:key name:n title:T(@"Renaming environment…") quiet:NO input:nil completion:nil];
}
- (void)newTerminal:(id)sender{(void)sender;NSString *name=[self selected];if(name)[self operation:@[@"env",@"terminal",name] title:T(@"Opening Terminal…")];}
- (void)stop:(id)sender{
    (void)sender;NSString *n=[self selected],*key=self.selectedKey;
    if(n&&[self confirm:@"Stop environment?" message:@"This ends its terminals and services. Other environments keep running."]){
        __weak TramesManager *weakSelf=self;
        [self run:@[@"env",@"stop",n] owner:key name:n title:T(@"Stopping and saving…") quiet:NO input:nil completion:^(NSString *out,int code){(void)out;if(!code)[weakSelf.pendingRestart removeObject:key];}];
    }
}
- (void)more:(id)sender {
    NSDictionary *r=[self selectedRow];
    BOOL valid=[r[@"config"] isKindOfClass:NSDictionary.class];
    BOOL running=valid && [r[@"state"] hasPrefix:@"running"];
    BOOL busy=[self hasWork:self.selectedKey];
    BOOL android=valid && [TMValue(r,@"config.environment.type") isEqual:@"android"];
    BOOL debian=valid && [TMValue(r,@"config.image.distribution") isEqual:@"debian"];
    BOOL alpine=valid && [TMValue(r,@"config.image.distribution") isEqual:@"alpine"];
    NSMenu *menu=[NSMenu new];menu.autoenablesItems=NO;
    NSArray *items=@[
        @[@"Restart",NSStringFromSelector(@selector(restart:)),@(running && !busy)],
        @[@"Start with Guest Kernel…",NSStringFromSelector(@selector(startGuestKernel:)),@(valid && !running && !busy)],
        @[@"Rename…",NSStringFromSelector(@selector(rename:)),@(valid && !running && !busy)],
        @[@"Set as Default",NSStringFromSelector(@selector(setDefault:)),@(valid && !busy)],
        @[@"Install Tools…",NSStringFromSelector(@selector(tools:)),@(debian && !running && !busy)],
        @[@"Prepare systemd…",NSStringFromSelector(@selector(prepareSystemd:)),@(valid && !alpine && !android && !running && !busy)],
        @[@"Install APK…",NSStringFromSelector(@selector(installAPK:)),@(android && !busy)],
        @[@"Backup…",NSStringFromSelector(@selector(backup:)),@(valid && !running && !busy)],
        @[@"Restore…",NSStringFromSelector(@selector(restore:)),@YES],
        @[@"Import Store…",NSStringFromSelector(@selector(importStore:)),@YES],
        @[@"Show Configuration in Finder",NSStringFromSelector(@selector(revealConfig:)),@(r!=nil)],
        @[@"Diagnostics",NSStringFromSelector(@selector(doctor:)),@YES],
        @[@"Delete…",NSStringFromSelector(@selector(remove:)),@(r!=nil && !running && !busy)],
    ];
    for(NSArray *entry in items){
        NSMenuItem *item=[[NSMenuItem alloc]initWithTitle:T(entry[0]) action:NSSelectorFromString(entry[1]) keyEquivalent:@""];
        item.target=self;item.enabled=[entry[2] boolValue];[menu addItem:item];
    }
    NSView *view=sender;[menu popUpMenuPositioningItem:nil atLocation:NSMakePoint(0,view.bounds.size.height) inView:view];
}
- (void)setDefault:(id)sender{(void)sender;NSString *n=[self selected];if(n)[self operation:@[@"config",@"--global",@"set",@"default_environment",n] title:T(@"Saving default environment…")];}
- (void)globalSetting:(NSPopUpButton *)sender{NSString *n=sender.selectedItem.representedObject;if(n.length)[self run:@[@"config",@"--global",@"set",@"default_environment",n] owner:@"global-settings" name:@"" title:T(@"Saving default environment…") quiet:NO input:nil completion:nil];}
- (void)prepareSystemd:(id)sender{(void)sender;NSString *n=[self selected];if(n&&[self confirm:@"Prepare systemd?" message:@"Stop the environment first. This installs the required guest dependencies."])[self operation:@[@"env",@"setup",n,@"--init",@"systemd"] title:T(@"Preparing systemd…")];}
- (void)tools:(id)sender {
    (void)sender;NSDictionary *r=[self selectedRow];if(![TMValue(r,@"config.image.distribution") isEqual:@"debian"]){[self showError:T(@"Tool presets are available for built-in Debian environments.")];return;}
    NSAlert *a=dialog(@"Install Debian Tools",@"Stop the environment first. Install daily tools or add C/C++ and Python development tools. Existing files and settings are preserved.");NSPopUpButton *p=[[NSPopUpButton alloc]initWithFrame:NSZeroRect pullsDown:NO];[p addItemsWithTitles:@[T(@"Daily tools"),T(@"Daily + development tools")]];a.accessoryView=accessory(@[p],370);if([a runModal]==NSAlertFirstButtonReturn)[self operation:@[@"env",@"packages",r[@"name"],p.indexOfSelectedItem?@"development":@"standard"] title:T(@"Installing Debian tools…")];
}
- (void)installAPK:(id)sender{(void)sender;if(![TMValue([self selectedRow],@"config.environment.type") isEqual:@"android"]){[self showError:T(@"Choose an Android environment first.")];return;}NSURL *url=pick(@"Choose an Android APK to install. Open the desktop and let Android finish starting first.",NO);if(url)[self operation:@[@"-e",[self selected],@"apk",@"install",url.path] title:T(@"Installing APK…")];}
- (void)saveConfiguration:(id)sender {
    (void)sender;[self.window makeFirstResponder:nil];NSDictionary *row=[self selectedRow];if(!row||![self draft].count)return;
    NSString *key=self.selectedKey,*name=row[@"name"];NSDictionary *changes=[[self draft] copy];NSString *revision=self.revisions[key]?:row[@"revision"];
    NSData *body=[NSJSONSerialization dataWithJSONObject:@{@"version":@1,@"revision":revision,@"changes":changes} options:0 error:nil];__weak TramesManager *weakSelf=self;
    [self run:@[@"_manager",@"validate",key] owner:[@"query:validate:" stringByAppendingString:key] name:name title:T(@"Checking configuration…") quiet:YES input:body completion:^(NSString *out,int code){
        TramesManager *owner=weakSelf;if(code){[owner showError:out];return;}NSDictionary *result=[NSJSONSerialization JSONObjectWithData:[out dataUsingEncoding:NSUTF8StringEncoding] options:0 error:nil];NSMutableString *summary=[NSMutableString new];for(NSDictionary *change in result[@"changes"])[summary appendFormat:@"%@\n%@ → %@\n\n",change[@"path"],TMString(change[@"before"]),TMString(change[@"after"])];
        NSAlert *a=dialog(@"Save configuration?",@"The running environment continues unchanged. Saved settings apply on the next start.");a.informativeText=[NSString stringWithFormat:@"%@\n\n%@",name,T(@"The running environment continues unchanged. Saved settings apply on the next start.")];
        NSTextView *text=[[NSTextView alloc]initWithFrame:NSMakeRect(0,0,520,230)];text.editable=NO;text.string=summary;text.font=[NSFont monospacedSystemFontOfSize:12 weight:NSFontWeightRegular];NSScrollView *s=[[NSScrollView alloc]initWithFrame:text.frame];s.documentView=text;TMConfigureScroll(s);a.accessoryView=s;
        [a beginSheetModalForWindow:owner.window completionHandler:^(NSModalResponse response){if(response!=NSAlertFirstButtonReturn)return;
            [owner run:@[@"_manager",@"save",key] owner:key name:name title:T(@"Saving configuration…") quiet:NO input:body completion:^(NSString *output,int status){(void)output;if(!status){if([owner.drafts[key] isEqual:changes])[owner.drafts removeObjectForKey:key];[owner.revisions removeObjectForKey:key];[owner.pendingRestart addObject:key];}}];
        }];
    }];
}
- (void)discardConfiguration:(id)sender{(void)sender;[self.window makeFirstResponder:nil];[self.drafts removeObjectForKey:self.selectedKey];[self.revisions removeObjectForKey:self.selectedKey];[self render];}
- (void)externalEditor:(id)sender {
    (void)sender;NSDictionary *row=[self selectedRow];NSString *path=row[@"profile"]?:[row[@"path"] stringByAppendingPathComponent:@"env.toml"];if(!path)return;
    if([NSFileManager.defaultManager fileExistsAtPath:path]){TMEditFile(path);return;}
    if(![self confirm:@"Create a host profile?" message:@"This copies the effective guest settings into a host env.toml. Future starts use that explicit profile."])return;
    NSData *body=[NSJSONSerialization dataWithJSONObject:@{@"version":@1,@"revision":row[@"revision"],@"changes":@{}} options:0 error:nil];
    [self run:@[@"_manager",@"save",self.selectedKey] owner:self.selectedKey name:row[@"name"] title:T(@"Creating host profile…") quiet:NO input:body completion:^(NSString *out,int code){(void)out;if(!code)TMEditFile(path);}];
}
- (void)revealConfig:(id)sender{(void)sender;NSString *path=[self selectedRow][@"path"];if(path)[NSWorkspace.sharedWorkspace activateFileViewerSelectingURLs:@[[NSURL fileURLWithPath:path]]];}
- (void)kernelChanged:(NSControl *)sender {
    if(self.rendering)return;
    NSDictionary *row=[self selectedRow];if(!row)return;
    NSString *key=self.selectedKey,*base=row[@"revision"];
    NSString *kernel=[TMValue(row,@"deployment.kernel") isEqual:@"guest"]?@"guest":@"hosted";
    NSString *defaultNet=[TMValue(row,@"config.network.mode") isEqual:@"host"]?@"outbound":@"offline";
    NSString *net=TMString(TMValue(row,@"deployment.network"));if(![@[@"host",@"outbound",@"offline"] containsObject:net])net=defaultNet;
    id rawShares=TMValue(row,@"deployment.shares");BOOL shares=[rawShares isKindOfClass:NSNumber.class] && [rawShares boolValue];
    if([sender.identifier isEqual:@"deployment.kernel"])kernel=((NSPopUpButton *)sender).selectedItem.representedObject;
    else if([sender.identifier isEqual:@"deployment.network"])net=((NSPopUpButton *)sender).selectedItem.representedObject;
    else if([sender.identifier isEqual:@"deployment.shares"])shares=((NSButton *)sender).state==NSControlStateValueOn;
    __weak TramesManager *weakSelf=self;
    [self run:@[@"_manager",@"kernel",key,kernel,net,shares?@"on":@"off",base] owner:key name:row[@"name"] title:T(@"Saving startup kernel…") quiet:NO input:nil completion:^(NSString *out,int code){
        TramesManager *owner=weakSelf;
        if(code){[owner showError:out];return;}
        NSDictionary *result=[NSJSONSerialization JSONObjectWithData:[out dataUsingEncoding:NSUTF8StringEncoding] options:0 error:nil];
        if([owner.revisions[key] isEqual:base] && [result[@"revision"] isKindOfClass:NSString.class])owner.revisions[key]=result[@"revision"];
        if([row[@"state"] hasPrefix:@"running"])[owner.pendingRestart addObject:key];
    }];
}
- (void)permission:(NSPopUpButton *)sender {
    NSString *cap=sender.identifier;BOOL allow=sender.indexOfSelectedItem==1;NSDictionary *row=[self selectedRow];NSString *key=self.selectedKey,*base=row[@"revision"];
    NSDictionary *description=nil;for(NSDictionary *c in self.snapshot[@"capabilities"])if([c[@"key"] isEqual:cap])description=c;
    if(!description)return;
    __weak TramesManager *weakSelf=self;
    [self run:@[@"_manager",@"permission",key,cap,allow?@"on":@"off",base] owner:key name:row[@"name"] title:T(@"Saving host grant…") quiet:NO input:nil completion:^(NSString *out,int code){
        TramesManager *owner=weakSelf;if(code){[owner showError:out];return;}NSDictionary *result=[NSJSONSerialization JSONObjectWithData:[out dataUsingEncoding:NSUTF8StringEncoding] options:0 error:nil];
        if([owner.revisions[key] isEqual:base])owner.revisions[key]=result[@"revision"];
        [owner.pendingRestart addObject:key];
    }];
}
- (void)share:(id)sender {
    (void)sender;NSURL *url=pick(@"Select a host folder to share with Linux.",YES);if(!url)return;
    NSDictionary *row=[self selectedRow];NSDictionary *existingShares=TMValue(row,@"grants.shares");
    NSCharacterSet *allowed=[NSCharacterSet characterSetWithCharactersInString:@"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_"];
    NSMutableString *baseAlias=[NSMutableString new];
    for(NSUInteger i=0;i<url.lastPathComponent.length;i++){unichar ch=[url.lastPathComponent characterAtIndex:i];if([allowed characterIsMember:ch])[baseAlias appendFormat:@"%C",ch];}
    if(!baseAlias.length)[baseAlias appendString:@"project"];
    NSString *defaultAlias=[baseAlias copy];NSUInteger suffix=2;
    while([existingShares isKindOfClass:NSDictionary.class] && existingShares[defaultAlias])defaultAlias=[NSString stringWithFormat:@"%@-%lu",baseAlias,(unsigned long)suffix++];
    NSString *defaultTarget=[@"/mnt/" stringByAppendingString:defaultAlias];
    NSAlert *a=dialog(@"Shared Folder",@"The host path stays in this Mac's grants. TOML stores only the share alias and guest path.");NSTextField *alias=input(defaultAlias,T(@"Share alias")),*target=input(defaultTarget,T(@"Guest path"));NSButton *ro=[NSButton checkboxWithTitle:T(@"Read only") target:nil action:nil];a.accessoryView=accessory(@[TMRow(@"Share alias",@"",alias),TMRow(@"Guest path",@"",target),ro],530);if([a runModal]!=NSAlertFirstButtonReturn)return;
    NSString *aliasValue=[alias.stringValue stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    NSString *targetValue=[target.stringValue stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    if(!aliasValue.length || [aliasValue rangeOfCharacterFromSet:allowed.invertedSet].location!=NSNotFound){[self showError:T(@"Share alias must use letters, numbers, '-' or '_'.")];return;}
    if(![targetValue hasPrefix:@"/"] || targetValue.length<2){[self showError:T(@"Guest path must be an absolute path starting with '/'.")];return;}
    NSString *key=self.selectedKey,*name=[self selected];NSMutableArray *mounts=[NSMutableArray arrayWithArray:[self draft][@"mounts"]?:row[@"config"][@"mounts"]?:@[]];[mounts filterUsingPredicate:[NSPredicate predicateWithBlock:^BOOL(NSDictionary *m,NSDictionary *bindings){(void)bindings;return ![m[@"target"] isEqual:targetValue];}]];[mounts addObject:@{@"share":aliasValue,@"target":targetValue,@"readonly":[NSNumber numberWithBool:ro.state==NSControlStateValueOn]}];
    __weak TramesManager *weakSelf=self;[self run:@[@"env",@"grant",name,@"share",aliasValue,url.path,ro.state?@"ro":@"rw"] owner:key name:name title:T(@"Authorizing shared folder…") quiet:NO input:nil completion:^(NSString *out,int code){(void)out;if(code)return;TramesManager *owner=weakSelf;if(!owner.drafts[key])owner.drafts[key]=[NSMutableDictionary new];owner.drafts[key][@"mounts"]=mounts;if(!owner.revisions[key])owner.revisions[key]=row[@"revision"];owner.tabs.selectedSegment=2;}];
}
- (void)revokeShare:(TMButton *)sender{if([self confirm:@"Revoke this shared folder?" message:@"This removes the directory grant on this Mac. Existing environment files are preserved."])[self operation:@[@"env",@"grant",[self selected],@"unshare",sender.payload] title:T(@"Saving host grant…")];}
- (void)removeMount:(TMButton *)sender{NSMutableArray *mounts=[NSMutableArray arrayWithArray:[self draft][@"mounts"]?:[self selectedRow][@"config"][@"mounts"]?:@[]];NSUInteger i=[sender.payload unsignedIntegerValue];if(i<mounts.count){[mounts removeObjectAtIndex:i];[self change:@"mounts" value:mounts];[self render];}}
- (void)editPorts:(id)sender {
    (void)sender;if(self.createController)return;TMPortsController *c=[TMPortsController new];c.manager=self;c.key=self.selectedKey;
    NSArray *existing=[self draft][@"network.publish"]?:[self selectedRow][@"config"][@"network"][@"publish"]?:@[];
    c.initialRules=existing;c.rules=[NSMutableArray new];for(NSDictionary *p in existing)[c.rules addObject:[p mutableCopy]];
    c.window=[[NSPanel alloc]initWithContentRect:NSMakeRect(0,0,600,350) styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];NSStackView *root=TMStack(@[],YES);root.alignment=NSLayoutAttributeWidth;root.edgeInsets=NSEdgeInsetsMake(20,20,20,20);TMPin(root,c.window.contentView,0);[root addArrangedSubview:TMLabel(T(@"Published ports"),20,NO)];
    c.table=[NSTableView new];c.table.dataSource=c;c.table.delegate=c;for(NSArray *column in @[@[@"protocol",@"Protocol"],@[@"host",@"Host address and port"],@[@"guest",@"Guest port"]]){NSTableColumn *col=[[NSTableColumn alloc]initWithIdentifier:column[0]];col.title=T(column[1]);col.editable=YES;col.width=[column[0] isEqual:@"host"]?280:110;[c.table addTableColumn:col];}NSScrollView *scroll=[NSScrollView new];scroll.documentView=c.table;TMConfigureScroll(scroll);[scroll.heightAnchor constraintGreaterThanOrEqualToConstant:160].active=YES;[root addArrangedSubview:scroll];[root addArrangedSubview:TMStack(@[TMButtonMake(@"Add",c,@selector(add:),nil),TMButtonMake(@"Remove",c,@selector(remove:),nil),TMButtonMake(@"Cancel",c,@selector(cancel:),nil),TMButtonMake(@"Keep Changes",c,@selector(save:),nil)],NO)];self.createController=c;[self.window beginSheet:c.window completionHandler:nil];
}
- (void)backup:(id)sender{(void)sender;NSString *n=[self selected];if(!n)return;NSSavePanel *p=[NSSavePanel savePanel];p.nameFieldStringValue=[n stringByAppendingString:@".trames.tar.gz"];p.message=T(@"Stop the environment first. Existing backups will not be overwritten.");if([p runModal]==NSModalResponseOK)[self operation:@[@"env",@"backup",n,p.URL.path] title:T(@"Creating verified backup…")];}
- (void)restore:(id)sender{(void)sender;NSURL *url=pick(@"Choose a Trames backup.",NO);if(!url)return;NSString *n=askName(@"Restore as New Environment");if(n){self.pendingSelectionName=n;[self run:@[@"env",@"restore",n,url.path] owner:[@"create:" stringByAppendingString:n] name:n title:T(@"Verifying and restoring backup…") quiet:NO input:nil completion:nil];}}
- (void)importStore:(id)sender{(void)sender;NSURL *url=pick(@"Select an existing, stopped Trames private store (containing manifest and objects). A separate copy will be created.",YES);if(!url)return;NSString *n=askName(@"Import Existing Store");if(n){self.pendingSelectionName=n;[self run:@[@"env",@"import-store",n,url.path] owner:[@"create:" stringByAppendingString:n] name:n title:T(@"Importing existing environment…") quiet:NO input:nil completion:nil];}}
- (void)remove:(id)sender{
    (void)sender;NSString *n=[self selected],*key=self.selectedKey;
    if(n&&[self confirm:@"Delete Environment?" message:@"All private files in this environment will be deleted. Shared host folders are preserved. Create a backup first if needed."]){
        __weak TramesManager *weakSelf=self;
        [self run:@[@"env",@"remove",n,@"--yes"] owner:key name:n title:T(@"Deleting environment…") quiet:NO input:nil completion:^(NSString *out,int code){(void)out;if(!code)[weakSelf.pendingRestart removeObject:key];}];
    }
}
- (void)doctor:(id)sender{
    (void)sender;__weak TramesManager *weakSelf=self;
    [self run:@[@"env",@"doctor"] owner:@"query:doctor" name:@"" title:T(@"Collecting version and environment information…") quiet:YES input:nil completion:^(NSString *out,int code){
        TramesManager *owner=weakSelf;
        if(code){[owner showError:out];return;}
        showTextSheet(owner.window,T(@"Diagnostics"),T(@"Version and environment information"),out);
    }];
}
- (void)showAbout:(id)sender{
    (void)sender;
    NSString *name=[NSBundle.mainBundle objectForInfoDictionaryKey:@"CFBundleDisplayName"]?:@"Trames";
    NSString *version=[NSBundle.mainBundle objectForInfoDictionaryKey:@"CFBundleShortVersionString"]?:TMString(self.snapshot[@"app_version"]);
    NSAlert *a=[NSAlert new];a.messageText=version.length?[NSString stringWithFormat:@"%@ %@",name,version]:name;
    a.informativeText=T(@"Trames is licensed under GPL-3.0-or-later. Third-party notices are included in the application bundle.");
    [a addButtonWithTitle:T(@"OK")];[a addButtonWithTitle:T(@"Third-Party Notices…")];
    __weak TramesManager *weakSelf=self;
    [a beginSheetModalForWindow:self.window completionHandler:^(NSModalResponse response){if(response==NSAlertSecondButtonReturn)[weakSelf showNotices:nil];}];
}
- (void)showNotices:(id)sender{
    (void)sender;
    NSString *path=[NSBundle.mainBundle pathForResource:@"THIRD_PARTY_NOTICES" ofType:@"txt"];
    if(!path.length){
        NSString *candidate=[[[NSBundle.mainBundle.bundlePath stringByDeletingLastPathComponent] stringByDeletingLastPathComponent] stringByAppendingPathComponent:@"THIRD_PARTY_NOTICES.txt"];
        if([NSFileManager.defaultManager fileExistsAtPath:candidate])path=candidate;
    }
    if(path.length && [NSFileManager.defaultManager fileExistsAtPath:path]){
        NSString *text=[NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
        if(text.length){showTextSheet(self.window,T(@"Third-Party Notices"),path,text);return;}
    }
    [self showError:T(@"Third-party notices file was not found in this bundle.")];
}
- (void)createNetwork:(id)sender{(void)sender;NSAlert *a=dialog(@"New Trames Network",@"Private networking belongs to Trames; no host bridge is installed.");NSTextField *name=input(@"development",T(@"Network name"));NSButton *nat=[NSButton checkboxWithTitle:T(@"Allow external access through NAT") target:nil action:nil];nat.state=NSControlStateValueOn;a.accessoryView=accessory(@[name,nat],400);if([a runModal]==NSAlertFirstButtonReturn){NSMutableArray *args=[NSMutableArray arrayWithArray:@[@"network",@"create",name.stringValue]];if(!nat.state)[args addObject:@"--internal"];[self run:args owner:[@"network:" stringByAppendingString:name.stringValue] name:name.stringValue title:T(@"Creating network…") quiet:NO input:nil completion:nil];}}
@end
