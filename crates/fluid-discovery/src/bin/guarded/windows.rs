//! Windows 进程边界。创建子进程时协调方单线程，收取线程在创建后启动并在下一次启动前结束。
//! 仅创建本轮临时容器配置，不接受命令行提供的路径、身份或 ACL。
use std::{
    ffi::OsStr,
    fs::File,
    io::{self, Read},
    mem::size_of,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{
        Authorization::*,
        Isolation::{CreateAppContainerProfile, DeleteAppContainerProfile},
        *,
    },
    Storage::FileSystem::CreateDirectoryW,
    System::{
        JobObjects::*, Threading::*, WindowsProgramming::PROCESS_CREATION_CHILD_PROCESS_RESTRICTED,
    },
};

const LIMIT: usize = 128 * 1024 * 1024;

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
#[track_caller]
fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        let e = io::Error::last_os_error();
        Err(io::Error::other(format!(
            "Windows call at line {}: {e}",
            std::panic::Location::caller().line()
        )))
    } else {
        Ok(())
    }
}
fn require(ok: bool, why: &str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(why.to_string()))
    }
}

// 仅在 Create 成功时接管临时配置，不复用、清理任何同名的旧配置。
pub struct Identity(PSID, Vec<u16>);
impl Drop for Identity {
    fn drop(&mut self) {
        if let Err(e) = self.cleanup() {
            eprintln!("profile cleanup: {e}");
        }
        unsafe {
            FreeSid(self.0);
        }
    }
}
impl Identity {
    pub fn create(name: &str) -> io::Result<Self> {
        let mut sid = null_mut();
        let name = wide(name);
        // SAFETY: 以零结尾的名称有效至返回，成功后由本类型管理 SID。
        let hr = unsafe {
            CreateAppContainerProfile(
                name.as_ptr(),
                name.as_ptr(),
                name.as_ptr(),
                null(),
                0,
                &mut sid,
            )
        };
        if hr != 0 || sid.is_null() {
            return Err(io::Error::other(format!("create profile HRESULT {hr:#x}")));
        }
        Ok(Self(sid, name))
    }
    pub fn cleanup(&mut self) -> io::Result<()> {
        if self.1.is_empty() {
            return Ok(());
        }
        let hr = unsafe { DeleteAppContainerProfile(self.1.as_ptr()) };
        if hr != 0 {
            return Err(io::Error::other(format!("delete profile HRESULT {hr:#x}")));
        }
        self.1.clear();
        Ok(())
    }
    pub fn text(&self) -> io::Result<String> {
        sid_text(self.0)
    }
}

fn sid_text(sid: PSID) -> io::Result<String> {
    let mut p = null_mut();
    // SAFETY: 仅在调用方持有 SID 或令牌缓冲时访问；字符串以零结尾。
    unsafe {
        check(ConvertSidToStringSidW(sid, &mut p))?;
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        LocalFree(p.cast());
        Ok(s)
    }
}

struct Token(OwnedHandle);
impl Token {
    fn open(process: HANDLE) -> io::Result<Self> {
        let mut t = null_mut();
        unsafe {
            check(OpenProcessToken(process, TOKEN_QUERY, &mut t))?;
            Ok(Self(OwnedHandle::from_raw_handle(t)))
        }
    }
    // 缓冲位于堆上，移动 Vec 不改变内部 SID 指针。查询超长一律拒绝。
    fn info(&self, class: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<usize>> {
        let mut data = vec![0usize; 512];
        let mut len = 0;
        unsafe {
            check(GetTokenInformation(
                self.0.as_raw_handle(),
                class,
                data.as_mut_ptr().cast(),
                std::mem::size_of_val(&data[..]) as u32,
                &mut len,
            ))?;
        }
        Ok(data)
    }
    fn verify(&self, role: &Identity) -> io::Result<()> {
        let is_container = self.info(TokenIsAppContainer)?;
        let id = self.info(TokenAppContainerSid)?;
        let caps = self.info(TokenCapabilities)?;
        // SAFETY: 三类查询分别返回 DWORD、TOKEN_APPCONTAINER_INFORMATION 和
        // TOKEN_GROUPS。后者只读取首个 DWORD，数组对齐至少为指针宽度。
        unsafe {
            let sid = (*id.as_ptr().cast::<TOKEN_APPCONTAINER_INFORMATION>()).TokenAppContainer;
            require(
                *is_container.as_ptr().cast::<u32>() == 1
                    && !sid.is_null()
                    && EqualSid(sid, role.0) != 0
                    && *caps.as_ptr().cast::<u32>() == 0,
                "unexpected token",
            )?;
        }
        Ok(())
    }
}

// 以受保护 DACL 原子创建全新目录。拒绝预先存在的路径，不调整上级权限。
pub fn directory(path: &Path, roles: &[&Identity], inherit: bool) -> io::Result<()> {
    let token = Token::open(unsafe { GetCurrentProcess() })?;
    let info = token.info(TokenUser)?;
    let owner = sid_text(unsafe { (*info.as_ptr().cast::<TOKEN_USER>()).User.Sid })?;
    let mut acl = format!("D:P(A;OICI;FA;;;{owner})(A;OICI;FA;;;SY)");
    let flags = if inherit { "OICI" } else { "" };
    for id in roles {
        acl.push_str(&format!("(A;{flags};FRFX;;;{})", id.text()?));
    }
    let mut desc = null_mut();
    // SAFETY: 描述符与 UTF-16 路径在创建期间有效，失败也释放描述符。
    unsafe {
        check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide(acl).as_ptr(),
            SDDL_REVISION_1,
            &mut desc,
            null_mut(),
        ))?;
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: desc,
            bInheritHandle: 0,
        };
        let r = check(CreateDirectoryW(wide(path).as_ptr(), &sa));
        LocalFree(desc);
        r
    }
}

struct Attributes(Vec<usize>);
impl Attributes {
    fn new() -> io::Result<Self> {
        let mut len = 0;
        unsafe {
            InitializeProcThreadAttributeList(null_mut(), 4, 0, &mut len);
            require(len > 0, "attribute size")?;
            let mut data = vec![0usize; len.div_ceil(size_of::<usize>())];
            check(InitializeProcThreadAttributeList(
                data.as_mut_ptr().cast(),
                4,
                0,
                &mut len,
            ))?;
            Ok(Self(data))
        }
    }
    // SAFETY: 调用者保持值与其中的指针有效，直到属性列表被销毁。
    unsafe fn add<T>(&mut self, key: u32, value: &T) -> io::Result<()> {
        unsafe {
            check(UpdateProcThreadAttribute(
                self.0.as_mut_ptr().cast(),
                0,
                key as usize,
                std::ptr::from_ref(value).cast(),
                size_of::<T>(),
                null_mut(),
                null(),
            ))
        }
    }
}
impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe {
            DeleteProcThreadAttributeList(self.0.as_mut_ptr().cast());
        }
    }
}

fn job() -> io::Result<OwnedHandle> {
    let limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
        BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
            LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
                | JOB_OBJECT_LIMIT_PROCESS_MEMORY,
            ActiveProcessLimit: 1,
            ..Default::default()
        },
        ProcessMemoryLimit: LIMIT,
        ..Default::default()
    };
    unsafe {
        let h = CreateJobObjectW(null(), null());
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        let owner = OwnedHandle::from_raw_handle(h);
        check(SetInformationJobObject(
            h,
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(&limits).cast(),
            size_of_val(&limits) as u32,
        ))?;
        Ok(owner)
    }
}

pub struct Reply {
    pub code: u32,
    pub timed_out: bool,
    pub bytes: Vec<u8>,
    pub error: Vec<u8>,
    pub peak: usize,
    pub cpu_100ns: i64,
}

fn bounded(pipe: io::PipeReader, limit: usize) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    pipe.take(limit as u64 + 1).read_to_end(&mut buf)?;
    require(buf.len() <= limit, "output exceeded limit")?;
    Ok(buf)
}

// 只有此模块的协调方可以传入固定程序名与固定分支。没有通用脚本入口。
pub fn run(
    role: &Identity,
    dir: &Path,
    name: &str,
    arg: &str,
    input: File,
    ms: u32,
) -> io::Result<Reply> {
    let exe = wide(dir.join(name));
    let mut command = wide(format!("{name} {arg}"));
    let cwd = wide(dir);
    let mut env = Vec::new();
    for key in ["LOCALAPPDATA", "SystemRoot"] {
        let mut entry = std::ffi::OsString::from(format!("{key}="));
        entry.push(
            std::env::var_os(key).ok_or_else(|| io::Error::other("missing system environment"))?,
        );
        env.extend(wide(entry));
    }
    env.push(0);
    let (out, writer) = io::pipe()?;
    let (err, diagnostics) = io::pipe()?;
    let handles = [
        input.as_raw_handle(),
        writer.as_raw_handle(),
        diagnostics.as_raw_handle(),
    ];
    let owner = job()?;
    let h = owner.as_raw_handle();
    let caps = SECURITY_CAPABILITIES {
        AppContainerSid: role.0,
        ..Default::default()
    };
    let children = PROCESS_CREATION_CHILD_PROCESS_RESTRICTED;
    let mut attrs = Attributes::new()?;
    let mut pi = PROCESS_INFORMATION::default();
    // SAFETY: 所有句柄独立拥有，白名单与身份、作业均活过属性列表。
    // 在创建时附加作业。挂起期间核对令牌，失败路径由最后一个作业句柄关闭回收。
    unsafe {
        for handle in handles {
            check(SetHandleInformation(
                handle,
                HANDLE_FLAG_INHERIT,
                HANDLE_FLAG_INHERIT,
            ))?;
        }
        attrs.add(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &handles)?;
        attrs.add(PROC_THREAD_ATTRIBUTE_JOB_LIST, &h)?;
        attrs.add(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &caps)?;
        attrs.add(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, &children)?;
        let si = STARTUPINFOEXW {
            StartupInfo: STARTUPINFOW {
                cb: size_of::<STARTUPINFOEXW>() as u32,
                dwFlags: STARTF_USESTDHANDLES,
                hStdInput: handles[0],
                hStdOutput: handles[1],
                hStdError: handles[2],
                ..Default::default()
            },
            lpAttributeList: attrs.0.as_mut_ptr().cast(),
        };
        check(CreateProcessW(
            exe.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            1,
            EXTENDED_STARTUPINFO_PRESENT
                | DETACHED_PROCESS
                | CREATE_UNICODE_ENVIRONMENT
                | CREATE_SUSPENDED,
            env.as_ptr().cast(),
            cwd.as_ptr(),
            &si.StartupInfo,
            &mut pi,
        ))
        .map_err(|e| io::Error::other(format!("CreateProcessW {name}: {e}")))?;
    }
    drop(attrs);
    drop((input, writer, diagnostics));
    // SAFETY: 成功创建返回两个新句柄。进程和线程由 OwnedHandle 唯一持有。
    let process = unsafe { OwnedHandle::from_raw_handle(pi.hProcess) };
    let thread = unsafe { OwnedHandle::from_raw_handle(pi.hThread) };
    let proc = process.as_raw_handle();
    Token::open(proc)?.verify(role)?;
    // 只有固定流场程序需要大输出。及时排空管道，超长时关读端并拒收。
    let cap = if (name, arg) == ("mac.exe", "--stream-48") {
        12 + 48 * 48 * 48 * 32
    } else {
        128
    };
    let reader = std::thread::Builder::new().spawn(move || bounded(out, cap))?;
    let mut assigned = 0;
    let mut code = 0;
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    let mut times = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
    let timed_out;
    unsafe {
        check(IsProcessInJob(proc, h, &mut assigned))?;
        require(assigned != 0, "missing job")?;
        check(QueryInformationJobObject(
            h,
            JobObjectExtendedLimitInformation,
            std::ptr::from_mut(&mut limits).cast(),
            size_of_val(&limits) as u32,
            null_mut(),
        ))?;
        let basic = limits.BasicLimitInformation;
        let required = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY;
        require(
            basic.LimitFlags & required == required
                && basic.ActiveProcessLimit == 1
                && limits.ProcessMemoryLimit == LIMIT,
            "job configuration",
        )?;
        require(ResumeThread(thread.as_raw_handle()) == 1, "resume")?;
        match WaitForSingleObject(proc, ms) {
            WAIT_OBJECT_0 => timed_out = false,
            WAIT_TIMEOUT => {
                timed_out = true;
                check(TerminateJobObject(h, 124))?;
                require(
                    WaitForSingleObject(proc, 2000) == WAIT_OBJECT_0,
                    "termination",
                )?;
            }
            _ => return Err(io::Error::last_os_error()),
        }
        check(GetExitCodeProcess(proc, &mut code))?;
        check(QueryInformationJobObject(
            h,
            JobObjectExtendedLimitInformation,
            std::ptr::from_mut(&mut limits).cast(),
            size_of_val(&limits) as u32,
            null_mut(),
        ))?;
        check(QueryInformationJobObject(
            h,
            JobObjectBasicAccountingInformation,
            std::ptr::from_mut(&mut times).cast(),
            size_of_val(&times) as u32,
            null_mut(),
        ))?;
    }
    require(
        times.TotalProcesses == 1 && limits.PeakProcessMemoryUsed <= LIMIT,
        &format!(
            "job limits {name} {arg} exit={code:#x} processes={} peak={} limit={} flags={} rejected={}",
            times.TotalProcesses,
            limits.PeakProcessMemoryUsed,
            limits.ProcessMemoryLimit,
            limits.BasicLimitInformation.LimitFlags,
            times.TotalTerminatedProcesses
        ),
    )?;
    Ok(Reply {
        code,
        timed_out,
        bytes: reader
            .join()
            .map_err(|_| io::Error::other("output reader"))??,
        error: bounded(err, 128)?,
        peak: limits.PeakProcessMemoryUsed,
        cpu_100ns: times.TotalUserTime + times.TotalKernelTime,
    })
}
